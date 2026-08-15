#[test]
fn technical_context_recognizes_real_world_safe_zones() {
    let text = "Node.js README.md https://example.com/a dev@example.com `foo.bar()` don't repeat yourself API-шлюз мaма";
    let tokens = tokenize(text);
    let spans = technical_spans(text, &tokens);
    for needle in [
        "Node.js",
        "README.md",
        "https://example.com/a",
        "dev@example.com",
        "`foo.bar()`",
        "don't repeat yourself",
    ] {
        let start = text.find(needle).unwrap();
        assert!(
            span_overlaps_technical(&spans, Span::new(start, start + needle.len())),
            "missing technical span for {needle}"
        );
    }
    assert!(is_intentional_mixed_script_compound("API-шлюз"));
    assert!(is_intentional_mixed_script_compound("JSON-файл"));
    assert!(!is_intentional_mixed_script_compound("мaма"));
}

#[test]
fn it_heavy_prose_does_not_trigger_surface_false_positives() {
    let ids = rule_ids(include_str!(
        "../../testdata/fixtures/practical/it_heavy_ru.txt"
    ));
    for forbidden in [
        "ru.punctuation.missing_space_after_mark",
        "ru.punctuation.no_space_before_mark",
        "ru.typography.multiple_spaces",
        "ru.orthography.sentence_initial_capital",
        "ru.style.document_abbreviation_first_mention_seed",
    ] {
        assert!(!ids.contains(forbidden), "unexpected {forbidden}: {ids:?}");
    }
}

#[test]
fn technical_safe_zones_do_not_hide_nearby_russian_errors() {
    let ids = rule_ids(include_str!(
        "../../testdata/fixtures/practical/it_heavy_errors.txt"
    ));
    for expected in [
        "ru.orthography.mixed_alphabet_word",
        "ru.orthography.ne_common_confusables",
        "ru.grammar.numeral_nominal_group_agreement_basic",
    ] {
        assert!(ids.contains(expected), "missing {expected}: {ids:?}");
    }
}

#[test]
fn technical_compound_rule_is_actionable_and_conservative() {
    let checker = checker();
    let issues = checker
        .check_with_options(
            "Нужны API шлюз и 3D модель, но API сервиса уже описан.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    let fixes = issues
        .iter()
        .filter(|issue| issue.rule_id == "ru.orthography.written_equivalents_complex_words")
        .map(|issue| issue.replacement.as_deref().unwrap_or_default())
        .collect::<Vec<_>>();
    assert_eq!(fixes, vec!["API-шлюз", "3D-модель"]);
}

#[test]
fn hash_variants_participate_in_russian_morphology() {
    let ids = rule_ids("Два новых хеш лежат рядом. Два новых хэш тоже лежат рядом.");
    assert!(ids.contains("ru.grammar.numeral_nominal_group_agreement_basic"));
}

#[test]
fn russian_it_nouns_extend_quantity_fixes() {
    let checker = checker();
    let issues = checker
        .check_with_options(
            "Два новых коммит готовы. Два новых токен просрочены. Два новых эндпоинт добавлены.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    let replacements = issues
        .iter()
        .filter(|issue| issue.rule_id == "ru.grammar.numeral_nominal_group_agreement_basic")
        .filter_map(|issue| issue.replacement.as_deref())
        .collect::<Vec<_>>();
    assert_eq!(
        replacements,
        vec![
            "Два новых коммита",
            "Два новых токена",
            "Два новых эндпоинта"
        ]
    );
}

#[test]
fn dictionary_proven_mixed_alphabet_typo_has_exact_fix() {
    let checker = checker();
    let issues = checker
        .check_with_options("Исправь мaма.", &strict_options())
        .unwrap()
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.orthography.mixed_alphabet_word")
        .expect("mixed alphabet issue");
    assert_eq!(issue.replacement.as_deref(), Some("мама"));
}


#[test]
fn mixed_script_technical_compounds_participate_in_russian_inflection_models() {
    let checker = checker();
    let options = strict_options();
    let cases = [
        (
            "Два новых API-шлюз готовы.",
            "ru.grammar.numeral_nominal_group_agreement_basic",
            "Два новых API-шлюза",
        ),
        (
            "Новая JSON-ответ готов.",
            "ru.grammar.nominal_group_modifier_agreement_basic",
            "Новый JSON-ответ",
        ),
        (
            "Идём к API-шлюза.",
            "ru.grammar.preposition_government_basic",
            "к API-шлюзу",
        ),
    ];
    for (text, rule_id, expected_replacement) in cases {
        let issues = checker
            .check_with_options(text, &options)
            .unwrap()
            .into_issues();
        assert!(issues.iter().any(|issue| {
            issue.rule_id == rule_id && issue.replacement.as_deref() == Some(expected_replacement)
        }), "missing {rule_id} => {expected_replacement} for {text}: {issues:?}");
    }
}


#[test]
fn technical_abbreviation_advice_ignores_formats_and_code_components() {
    let quiet = rule_ids(
        "TSV читается построчно. TSV сохраняется рядом с JSONL. JSONL тоже читается построчно. \
         ZIP распакован. ZIP проверен. LSP запущен. LSP отвечает. \
         Лицензии MIT и AGPL упомянуты явно; MIT и AGPL повторяются. \
         Файл `docs/CLI_USAGE.ru.md` ссылается на `TECHNICAL_TEXT.ru.md`; \
         `docs/CLI_USAGE.ru.md` и `TECHNICAL_TEXT.ru.md` повторены намеренно.",
    );
    assert!(
        !quiet.contains("ru.style.document_abbreviation_first_mention_seed"),
        "unexpected abbreviation advice: {quiet:?}"
    );

    let unknown = rule_ids("ПТК используется в отчёте. ПТК повторяется без расшифровки.");
    assert!(unknown.contains("ru.style.document_abbreviation_first_mention_seed"));
}


#[test]
fn intentional_mixed_script_compounds_are_technical_but_grammar_transparent() {
    let text = "Два новых API-шлюз готовы.";
    let tokens = orthos::text::tokenize(text);
    let spans = orthos::technical::technical_spans(text, &tokens);
    let start = text.find("API-шлюз").unwrap();
    let compound = Span::new(start, start + "API-шлюз".len());
    assert!(orthos::technical::span_overlaps_technical(&spans, compound));
    assert!(!orthos::technical::span_overlaps_grammar_opaque(&spans, compound));
}

#[test]
fn cloud_and_sre_compounds_are_quiet_and_inflectable() {
    let checker = checker();
    let options = strict_options();
    let cases = [
        ("S3 бакет создан.", "ru.orthography.written_equivalents_complex_words", "S3-бакет"),
        ("Два S3-бакет готовы.", "ru.grammar.numeral_noun_agreement", "Два S3-бакета"),
        ("Новый API-реплика готова.", "ru.grammar.nominal_group_modifier_agreement_basic", "Новая API-реплика"),
        ("Идём к S3-бакета.", "ru.grammar.preposition_government_basic", "к S3-бакету"),
    ];
    for (text, rule_id, expected) in cases {
        let issues = checker.check_with_options(text, &options).unwrap().into_issues();
        assert!(issues.iter().any(|issue| {
            issue.rule_id == rule_id && issue.replacement.as_deref() == Some(expected)
        }), "missing {rule_id} => {expected} for {text}: {issues:?}");
    }

    let ids = rule_ids("SRE использует SLO и SLI; RTO и RPO описаны в runbook.");
    assert!(
        !ids.contains("ru.style.document_abbreviation_first_mention_seed"),
        "unexpected SRE abbreviation advice: {ids:?}"
    );
}
