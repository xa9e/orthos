use super::*;

fn production() {
    let path = std::env::var_os("ORTHOS_MORPH_CACHE").expect("path to full opencorpora.bincache");
    assert!(dictionary::initialize(std::path::Path::new(&path), false));
}

#[test]
fn utf16_indices_are_half_open_and_invalid_byte_indices_have_no_value() {
    let text = "🧑‍💻 е\u{301} — Сабака.";
    let mut cursor = Utf16Cursor::default();
    for byte in 0..=text.len() {
        let expected = text.get(..byte).map(|part| part.encode_utf16().count());
        assert_eq!(
            cursor.range(text, byte, byte).ok(),
            expected.map(|unit| (unit, unit))
        );
    }
    let mut overlapping = Utf16Cursor::default();
    assert_eq!(overlapping.range(text, 0, "🧑‍💻".len()), Ok((0, 5)));
    assert_eq!(overlapping.range(text, 0, "🧑".len()), Ok((0, 2)));
    assert_eq!(overlapping.range(text, 0, 1), Err(CHECK_FAILED));
    assert_eq!(overlapping.range(text, 4, 0), Err(CHECK_FAILED));
    assert_eq!(
        overlapping.range(text, text.len(), text.len() + 1),
        Err(CHECK_FAILED)
    );
}

#[test]
fn never_accept_bad_index_input() {
    assert!(!dictionary::initialize(
        std::path::Path::new("missing"),
        false
    ));
}

#[test]
#[ignore = "requires ORTHOS_MORPH_CACHE (full morph-cache-v2)"]
fn production_offsets_after_emoji() {
    production();
    let text = "🧑‍💻 е\u{301} — Сабака.";
    let response = proofread(text, Profile::Default, Operation::Check).unwrap();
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
#[ignore = "requires ORTHOS_MORPH_CACHE (full morph-cache-v2)"]
fn nested_agreement_requires_the_complete_verified_closure() {
    production();
    let text = "Новый важный книга.";
    let response = proofread(text, Profile::Strict, Operation::Check).unwrap();
    assert_eq!(response["can_fix"], true);
    assert!(
        response["issues"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["verified"] == false)
    );
    let result = proofread(text, Profile::Strict, Operation::Fix).unwrap();
    assert_eq!(result["text"], "Новая важная книга.");
    assert_eq!(result["applied"], 2);
}

#[test]
#[ignore = "requires ORTHOS_MORPH_CACHE (full morph-cache-v2)"]
fn manual_review_and_legacy_hints_are_distinct_and_neither_allows_bulk_edits() {
    production();
    // Only the dictionary-backed infinitive has a manual edit proof.
    for (text, replacement, actionable) in [
        ("Надо учится.", "учиться", true),
        ("По приезду домой.", "По приезде", false),
    ] {
        let response = proofread(text, Profile::Strict, Operation::Check).unwrap();
        assert_eq!(response["total"], 1, "{text}: {response}");
        let issue = &response["issues"][0];
        assert_eq!(issue["replacement"], replacement);
        assert_eq!(issue["actionable"], actionable);
        assert_eq!(issue["verified"], false);
        assert_eq!(response["can_fix"], false);
        let result = proofread(text, Profile::Strict, Operation::Fix).unwrap();
        assert_eq!(result["changed"], false);
        assert_eq!(result["text"], text);
    }
}

#[test]
#[ignore = "requires ORTHOS_MORPH_CACHE (full morph-cache-v2)"]
fn never_apply_hidden_changes_beyond_the_visible_diagnostics_cap() {
    production();
    let input = "Сабака. ".repeat(MAX_ISSUES + 1);
    let response = proofread(&input, Profile::Default, Operation::Check).unwrap();
    assert_eq!(response["total"], MAX_ISSUES + 1);
    assert_eq!(response["truncated"], true);
    assert_eq!(response["can_fix"], false);
    assert_eq!(response["issues"].as_array().unwrap().len(), MAX_ISSUES);
    assert_eq!(
        proofread(&input, Profile::Default, Operation::Fix),
        Err(MANY_ISSUES)
    );
}

#[test]
#[ignore = "requires ORTHOS_MORPH_CACHE (full morph-cache-v2)"]
fn live_suggestion_budget_never_changes_explicit_fix_semantics() {
    production();
    let count = MAX_LIVE_EDITS + 1;
    let input = "Сабака. ".repeat(count);
    let response = proofread(&input, Profile::Default, Operation::Check).unwrap();
    assert_eq!(response["can_fix"], true);
    assert_eq!(response["truncated"], false);
    assert!(
        response["issues"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["verified"] == false)
    );
    let result = proofread(&input, Profile::Default, Operation::Fix).unwrap();
    assert_eq!(result["text"], "Собака. ".repeat(count));
}

#[test]
#[ignore = "requires ORTHOS_MORPH_CACHE (full morph-cache-v2)"]
fn shared_checker_keeps_the_app_and_service_profiles_independent() {
    production();
    std::thread::scope(|scope| {
        for strict in [true, false, true, false] {
            scope.spawn(move || {
                for _ in 0..3 {
                    let value = proofread(
                        "Конечно это риск.",
                        document_profile(strict),
                        Operation::Fix,
                    )
                    .unwrap();
                    assert_eq!(value["changed"], strict);
                }
            });
        }
    });
}

#[test]
#[ignore = "requires ORTHOS_MORPH_CACHE (full morph-cache-v2)"]
fn live_fragments_do_not_invent_sentence_boundaries_or_hide_real_typos() {
    production();
    for correct in ["собака", "И", "я не знаю", "Собака"] {
        let response = proofread(correct, Profile::Chat, Operation::Check).unwrap();
        assert_eq!(response["total"], 0, "{correct:?}: {response}");
        assert_eq!(
            proofread(correct, Profile::Chat, Operation::Fix).unwrap()["text"],
            correct
        );
    }
    for (wrong, right) in [
        ("сабака", "собака"),
        ("незнаю", "не знаю"),
        ("Девочка пришёл", "Девочка пришла"),
    ] {
        let response = proofread(wrong, Profile::Chat, Operation::Check).unwrap();
        assert_eq!(response["total"], 1, "{wrong:?}: {response}");
        assert_eq!(response["issues"][0]["verified"], true);
        assert_eq!(response["issues"][0]["replacement"], right);
        assert_eq!(
            proofread(wrong, Profile::Chat, Operation::Fix).unwrap()["text"],
            right
        );
    }
    // The full-document checker remains distinct from the typing profile.
    let response = proofread("собака", Profile::Default, Operation::Check).unwrap();
    assert_eq!(response["total"], 2);
}

#[test]
#[ignore = "requires ORTHOS_MORPH_CACHE (full morph-cache-v2)"]
fn lexical_repair_is_tappable_but_never_automatic() {
    production();
    let source = "🙂 ты неотвечаеш";
    let report = proofread(source, Profile::Chat, Operation::Check).unwrap();
    assert_eq!(report["total"], 1);
    assert_eq!(report["can_fix"], false);
    let item = &report["issues"][0];
    assert_eq!(item["start"], 6);
    assert_eq!(item["end"], source.encode_utf16().count());
    assert_eq!(item["replacement"], "не отвечаешь");
    assert_eq!(item["actionable"], true);
    assert_eq!(item["verified"], false);
    assert_eq!(
        proofread(source, Profile::Chat, Operation::Fix).unwrap()["text"],
        source
    );
    let mixed = proofread("ты неотвечаеш, сабака", Profile::Chat, Operation::Fix).unwrap();
    assert_eq!(mixed["applied"], 1);
    assert_eq!(mixed["text"], "ты неотвечаеш, собака");
}

#[test]
#[ignore = "requires ORTHOS_MORPH_CACHE (full morph-cache-v2)"]
fn generic_repeats_are_not_edits_and_dictionary_doubles_still_require_a_tap() {
    production();
    for profile in [Profile::Chat, Profile::Default, Profile::Strict] {
        for text in ["Спасиибо!", "Классс!", "Демократтия.", "Супеер!"]
        {
            let report = proofread(text, profile, Operation::Check).unwrap();
            assert_eq!(report["total"], 0, "{text}: {report}");
            assert_eq!(report["can_fix"], false);
            let fixed = proofread(text, profile, Operation::Fix).unwrap();
            assert_eq!(fixed["applied"], 0);
            assert_eq!(fixed["text"], text);
        }
        for (text, right) in [("Колличество.", "Количество"), ("Иммитация.", "Имитация")]
        {
            let report = proofread(text, profile, Operation::Check).unwrap();
            assert_eq!(report["total"], 1, "{text}: {report}");
            assert_eq!(report["can_fix"], false);
            let item = &report["issues"][0];
            assert_eq!(item["replacement"], right);
            assert_eq!(item["actionable"], true);
            assert_eq!(item["verified"], false);
            let fixed = proofread(text, profile, Operation::Fix).unwrap();
            assert_eq!(fixed["applied"], 0);
            assert_eq!(fixed["text"], text);
        }
    }
    let source = "🐈 спасиибо, колличество, сабака";
    let fixed = proofread(source, Profile::Chat, Operation::Fix).unwrap();
    assert_eq!(fixed["text"], "🐈 спасиибо, колличество, собака");
    assert_eq!(fixed["applied"], 1);
    let source = "он бродии";
    let fixed = proofread(source, Profile::Chat, Operation::Fix).unwrap();
    assert_eq!(fixed["text"], source);
    assert_eq!(fixed["applied"], 0);
}

#[test]
#[ignore = "requires ORTHOS_MORPH_CACHE (full morph-cache-v2)"]
fn productive_candidates_require_a_tap_and_never_authorize_bulk_fix() {
    production();
    for (source, selected, replacement) in [
        ("🧑‍💻 отделние", "отделние", "отделение"),
        ("🧑‍💻 докуимент", "докуимент", "документ"),
        ("🧑‍💻 ворпос", "ворпос", "вопрос"),
        ("👋 я отослал докумнеты", "докумнеты", "документы"),
        ("это олгоритм", "олгоритм", "алгоритм"),
        ("🧑‍💻 новая прлграмма работает", "прлграмма", "программа"),
        ("📲 новая клавратура работает", "клавратура", "клавиатура"),
        ("сможешли ты", "сможешли", "сможешь ли"),
        ("🙂 он ответилбы раньше", "ответилбы", "ответил бы"),
        ("😅 согласно приказа", "приказа", "приказу"),
        ("вопреки прогнозов", "прогнозов", "прогнозам"),
    ] {
        let report = proofread(source, Profile::Chat, Operation::Check).unwrap();
        assert_eq!(report["total"], 1, "{source}: {report}");
        assert_eq!(report["can_fix"], false);
        let item = &report["issues"][0];
        let (prefix, _) = source.split_once(selected).unwrap();
        let offset = prefix.encode_utf16().count();
        assert_eq!(item["start"], offset);
        assert_eq!(item["end"], offset + selected.encode_utf16().count());
        assert_eq!(item["actionable"], true);
        assert_eq!(item["verified"], false);
        assert_eq!(item["replacement"], replacement);
        let fix = proofread(source, Profile::Chat, Operation::Fix).unwrap();
        assert_eq!(fix["applied"], 0);
        assert_eq!(fix["text"], source);
    }
    let keyboard = proofread("прлграмма, сабака", Profile::Chat, Operation::Fix).unwrap();
    assert_eq!(keyboard["applied"], 1);
    assert_eq!(keyboard["text"], "прлграмма, собака");
    let source = "я отослал докумнеты, сабака";
    let mixed = proofread(source, Profile::Chat, Operation::Fix).unwrap();
    assert_eq!(mixed["applied"], 1);
    assert_eq!(mixed["text"], "я отослал докумнеты, собака");
}

#[test]
#[ignore = "requires ORTHOS_MORPH_CACHE (full morph-cache-v2)"]
fn tied_keys_are_never_promoted_to_a_single_fix() {
    production();
    let source = "🙂 проверка наьираемого текста";
    let report = proofread(source, Profile::Chat, Operation::Check).unwrap();
    assert_eq!(report["total"], 1);
    assert_eq!(report["can_fix"], false);
    let issue = &report["issues"][0];
    assert_eq!(issue["start"], 12);
    assert_eq!(issue["end"], 23);
    assert_eq!(issue["verified"], false);
    assert_eq!(issue["actionable"], false);
    assert!(issue["replacement"].is_null());
    let choices = issue["alternatives"].as_array().unwrap();
    assert_eq!(choices.len(), 2);
    for expected in ["набираемого", "натираемого"] {
        assert!(choices.contains(&json!(expected)));
    }
    let result = proofread(source, Profile::Chat, Operation::Fix).unwrap();
    assert_eq!(result["text"], source);
    assert_eq!(result["applied"], 0);
    let mixed = proofread("наьираемого, сабака", Profile::Chat, Operation::Fix).unwrap();
    assert_eq!(mixed["text"], "наьираемого, собака");
    assert_eq!(mixed["applied"], 1);
}

#[test]
#[ignore = "requires ORTHOS_MORPH_CACHE (full morph-cache-v2)"]
fn contextual_key_repairs_are_local_manual_edits_not_word_cache_entries() {
    production();
    for (text, expected) in [
        ("🙂 он пишкт", "пишет"),
        ("🙂 они пишкт", "пишут"),
        ("🙂 она пишкт", "пишет"),
    ] {
        let report = proofread(text, Profile::Chat, Operation::Check).unwrap();
        assert_eq!(report["total"], 1, "{text}: {report}");
        assert_eq!(report["can_fix"], false);
        let issue = &report["issues"][0];
        let end = text.encode_utf16().count();
        assert_eq!(issue["start"], end - "пишкт".encode_utf16().count());
        assert_eq!(issue["end"], end);
        assert_eq!(issue["replacement"], expected);
        assert!(issue["alternatives"].is_null());
        assert_eq!(issue["actionable"], true);
        assert_eq!(issue["verified"], false);
        let result = proofread(text, Profile::Chat, Operation::Fix).unwrap();
        assert_eq!(result["applied"], 0);
        assert_eq!(result["text"], text);
    }
    let isolated = proofread("пишкт", Profile::Chat, Operation::Check).unwrap();
    assert_eq!(isolated["total"], 0);
    let mixed = proofread("они пишкт, сабака", Profile::Chat, Operation::Fix).unwrap();
    assert_eq!(mixed["text"], "они пишкт, собака");
    assert_eq!(mixed["applied"], 1);
}
