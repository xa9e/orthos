#[test]
fn curated_technical_benchmark_matches_exact_rule_contract() {
    let checker = checker();
    let options = strict_options();
    // Keep the historical gold corpus intact: it still scores a missed
    // correction if the author actually wanted a repeated letter removed.
    // The product contract now requires abstaining on those bare repeats.
    let mut intentional_abstentions = 0;
    for line in include_str!("../../testdata/fixtures/eval/technical_practical.jsonl").lines() {
        if line.trim().is_empty() {
            continue;
        }
        let record: serde_json::Value = serde_json::from_str(line).expect("technical fixture JSON");
        let id = record["id"].as_str().expect("record id");
        let input = record["input"].as_str().expect("record input");
        let target = record["correction"].as_str().expect("record correction");
        let expected = record["metadata"]["expected_rule_ids"]
            .as_array()
            .expect("expected_rule_ids")
            .iter()
            .map(|value| value.as_str().expect("rule id").to_owned())
            .collect::<BTreeSet<_>>();
        let fired = checker
            .check_with_options(input, &options)
            .unwrap()
            .into_issues()
            .into_iter()
            .map(|issue| issue.rule_id.to_string())
            .collect::<BTreeSet<_>>();
        let repeat_only = expected.len() == 1
            && expected.contains("ru.orthography.cyrillic_lexicon_typo_basic")
            && input.char_indices().any(|(i, ch)| {
                input[..i].ends_with(ch)
                    && target.strip_prefix(&input[..i]) == Some(&input[i + ch.len_utf8()..])
            });
        if repeat_only {
            intentional_abstentions += 1;
            assert!(fired.is_empty(), "unexpected repeat correction for {id}: {fired:?}");
        } else {
            assert_eq!(
                fired, expected,
                "source expectation mismatch for {id}: {input}"
            );
        }

        let target_fired = checker
            .check_with_options(target, &options)
            .unwrap()
            .into_issues()
            .into_iter()
            .map(|issue| issue.rule_id.to_string())
            .collect::<BTreeSet<_>>();
        assert!(
            target_fired.is_empty(),
            "corrected target is not quiet for {id}: {target}; fired {target_fired:?}"
        );
    }
    assert_eq!(intentional_abstentions, 6);
}

#[test]
fn verified_fix_closure_composes_quantity_and_sentence_capitalization() {
    let checker = checker();
    let options = strict_options();
    let text = "два новых баг нашли.";
    let checked = checker.check_with_options(text, &options).unwrap();
    let planned = apply_verified_issue_replacements(text, checked.checked_issues());
    assert_eq!(planned.text(), "два новых бага нашли.");
    let fixed = retain_postcondition_safe_fix_closure(text, &checked, planned, |candidate| {
        checker.check_with_options(candidate, &options)
    })
    .unwrap();
    assert_eq!(fixed.text(), "Два новых бага нашли.");
    assert_eq!(fixed.stage_count(), 2);
}


#[test]
fn verified_fix_accepts_proven_russian_number_unit_spacing() {
    let checker = checker();
    let options = strict_options();
    let text = "Latency выросла до 500мс.";
    let checked = checker.check_with_options(text, &options).unwrap();
    let planned = apply_verified_issue_replacements(text, checked.checked_issues());
    assert_eq!(planned.text(), "Latency выросла до 500 мс.");
    assert_eq!(planned.applied().len(), 1);
}


#[test]
fn comma_separated_status_pairs_keep_local_subject_predicate_agreement() {
    let checker = checker();
    let options = strict_options();
    for (source, expected) in [
        (
            "read-only режим доступна, best-effort стратегия выбрана.",
            "режим доступен",
        ),
        (
            "read-only режим доступен, best-effort стратегия выбран.",
            "стратегия выбрана",
        ),
    ] {
        let checked = checker.check_with_options(source, &options).unwrap();
        assert!(checked.issues().iter().any(|issue| {
            issue.rule_id == "ru.grammar.subject_predicate_agreement_basic"
                && issue.replacement.as_deref() == Some(expected)
        }), "missing local agreement issue for {source}: {:?}", checked.issues());
    }

    let checked = checker
        .check_with_options(
            "read-only режим доступна, best-effort стратегия выбран.",
            &options,
        )
        .unwrap();
    let agreement = checked
        .issues()
        .iter()
        .filter(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .collect::<Vec<_>>();
    assert_eq!(agreement.len(), 2, "{agreement:?}");

    let inverted = checker
        .check_with_options("Сервис и сервер проверил инженер.", &options)
        .unwrap();
    assert!(
        !inverted
            .issues()
            .iter()
            .any(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic"),
        "object-order safety regressed: {:?}",
        inverted.issues()
    );
}

#[test]
fn english_engineering_phrase_islands_accept_ascii_and_typographic_apostrophes() {
    let checker = checker();
    let options = strict_options();
    for clean in [
        "Принцип don't repeat yourself полезен в ревью.",
        "Принцип don’t repeat yourself полезен в ревью.",
        "Don't Repeat Yourself (DRY) и KISS описаны в документации.",
        "Фраза «don't repeat yourself» приведена как английская формулировка.",
        "Используем best effort, fail open и read your writes как технические термины.",
    ] {
        let checked = checker.check_with_options(clean, &options).unwrap();
        assert!(checked.issues().is_empty(), "{clean}: {:?}", checked.issues());
    }
}

#[test]
fn legitimate_cyrillic_gerund_with_doubled_letter_is_not_a_typo() {
    let checker = checker();
    let options = strict_options();
    let checked = checker
        .check_with_options("Загрузить кэш, не меняя детекторы.", &options)
        .unwrap();
    assert!(
        !checked
            .issues()
            .iter()
            .any(|issue| issue.rule_id == "ru.orthography.cyrillic_lexicon_typo_basic"),
        "{:?}",
        checked.issues()
    );
}

#[test]
fn technical_ui_coordination_and_inflected_latin_stems_do_not_fake_russian_syntax() {
    let checker = checker();
    let options = strict_options();
    for clean in [
        "Они полезны для анализа документа и UI/debug, но допускают исключения.",
        "Перед commit-ом проверьте лицензию.",
        "Идём к API-шлюзу.",
    ] {
        let checked = checker.check_with_options(clean, &options).unwrap();
        assert!(
            !checked.issues().iter().any(|issue| matches!(
                issue.rule_id.as_str(),
                "ru.punctuation.comma_between_compound_sentence_parts"
                    | "ru.grammar.preposition_government_basic"
            )),
            "{clean}: {:?}",
            checked.issues()
        );
    }
}

#[test]
fn postpositive_participle_after_comma_is_not_attached_to_its_complement() {
    let checker = checker();
    let options = strict_options();
    let checked = checker
        .check_with_options("Паттерн, описывающий лингвистическую цель, стабилен.", &options)
        .unwrap();
    assert!(
        !checked
            .issues()
            .iter()
            .any(|issue| issue.rule_id == "ru.grammar.nominal_group_modifier_agreement_basic"),
        "{:?}",
        checked.issues()
    );
}
