use super::*;

#[test]
fn utf16_indices_are_half_open_and_invalid_byte_indices_have_no_value() {
    let text = "🧑‍💻 е\u{301} — Сабака.";
    let boundaries = utf16_boundaries(text);
    for (byte, value) in boundaries.iter().enumerate() {
        assert_eq!(
            *value,
            text.get(..byte).map(|part| part.encode_utf16().count())
        );
    }
    let response = proofread(text, false, Operation::Check).unwrap();
    let issue = response["issues"]
        .as_array()
        .unwrap()
        .iter()
        .find(|issue| issue["replacement"] == "Собака")
        .unwrap();
    let units: Vec<u16> = text.encode_utf16().collect();
    let start = issue["start"].as_u64().unwrap() as usize;
    let end = issue["end"].as_u64().unwrap() as usize;
    assert_eq!(String::from_utf16(&units[start..end]).unwrap(), "Сабака");
    assert_eq!(issue["verified"], true);
}

#[test]
fn nested_agreement_requires_the_complete_verified_closure() {
    let text = "Новый важный книга.";
    let response = proofread(text, true, Operation::Check).unwrap();
    assert_eq!(response["can_fix"], true);
    assert!(
        response["issues"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["verified"] == false)
    );
    let result = proofread(text, true, Operation::Fix).unwrap();
    assert_eq!(result["text"], "Новая важная книга.");
    assert_eq!(result["applied"], 2);
}

#[test]
fn low_confidence_hint_is_not_an_android_suggestion_or_an_automatic_fix() {
    let text = "Надо учится.";
    let response = proofread(text, true, Operation::Check).unwrap();
    assert_eq!(response["issues"][0]["replacement"], "учиться");
    assert_eq!(response["issues"][0]["verified"], false);
    assert_eq!(response["can_fix"], false);
    let result = proofread(text, true, Operation::Fix).unwrap();
    assert_eq!(result["changed"], false);
    assert_eq!(result["text"], text);
}

#[test]
fn never_apply_hidden_changes_beyond_the_visible_diagnostics_cap() {
    let input = "Сабака. ".repeat(MAX_ISSUES + 1);
    let response = proofread(&input, false, Operation::Check).unwrap();
    assert_eq!(response["total"], MAX_ISSUES + 1);
    assert_eq!(response["truncated"], true);
    assert_eq!(response["can_fix"], false);
    assert_eq!(response["issues"].as_array().unwrap().len(), MAX_ISSUES);
    assert_eq!(proofread(&input, false, Operation::Fix), Err(MANY_ISSUES));
}

#[test]
fn live_suggestion_budget_never_changes_explicit_fix_semantics() {
    let count = MAX_LIVE_EDITS + 1;
    let input = "Сабака. ".repeat(count);
    let response = proofread(&input, false, Operation::Check).unwrap();
    assert_eq!(response["can_fix"], true);
    assert_eq!(response["truncated"], false);
    assert!(
        response["issues"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["verified"] == false)
    );
    let result = proofread(&input, false, Operation::Fix).unwrap();
    assert_eq!(result["text"], "Собака. ".repeat(count));
}

#[test]
fn shared_checker_keeps_the_app_and_service_profiles_independent() {
    std::thread::scope(|scope| {
        for strict in [true, false, true, false] {
            scope.spawn(move || {
                for _ in 0..3 {
                    let value = proofread("Конечно это риск.", strict, Operation::Fix).unwrap();
                    assert_eq!(value["changed"], strict);
                }
            });
        }
    });
}

#[test]
fn live_fragments_do_not_invent_sentence_boundaries_or_hide_real_typos() {
    for correct in ["собака", "И", "я не знаю", "Собака"] {
        let response = proofread(correct, false, Operation::Fragment).unwrap();
        assert_eq!(response["total"], 0, "{correct:?}: {response}");
    }
    for (wrong, right) in [
        ("сабака", "собака"),
        ("незнаю", "не знаю"),
        ("Девочка пришёл", "Девочка пришла"),
    ] {
        let response = proofread(wrong, false, Operation::Fragment).unwrap();
        assert_eq!(response["total"], 1, "{wrong:?}: {response}");
        assert_eq!(response["issues"][0]["verified"], true);
        assert_eq!(response["issues"][0]["replacement"], right);
    }
    // The full-document checker remains distinct from the typing profile.
    let response = proofread("собака", false, Operation::Check).unwrap();
    assert_eq!(response["total"], 2);
}
