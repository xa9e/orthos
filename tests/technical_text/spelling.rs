#[test]
fn duplicated_cyrillic_letter_has_strong_dictionary_backed_fix() {
    let checker = checker();
    let options = strict_options();
    let issues = checker
        .check_with_options("Серверр недоступен.", &options)
        .unwrap()
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.orthography.cyrillic_lexicon_typo_basic")
        .expect("duplicate spelling issue");
    assert_eq!(issue.replacement.as_deref(), Some("Сервер"));
    assert!(issue.proof.as_ref().is_some_and(|proof| {
        proof.confidence() == orthos::SyntaxConfidence::Strong.into()
    }));

    let checked = checker
        .check_with_options("Серверр недоступен.", &options)
        .unwrap();
    let fixed = apply_verified_issue_replacements(
        "Серверр недоступен.",
        checked.checked_issues(),
    );
    assert_eq!(fixed.text(), "Сервер недоступен.");
}

#[test]
fn spelling_detector_ignores_known_words_code_and_short_tokens() {
    let ids = rule_ids("Сервер недоступен. Пакет `серверр` тестовый. Домм там.");
    assert!(
        !ids.contains("ru.orthography.cyrillic_lexicon_typo_basic"),
        "known/code/short surfaces leaked into generic spelling: {ids:?}"
    );
}

#[test]
fn curated_spelling_aliases_cover_common_missing_letter_and_transposition_typos() {
    let checker = checker();
    let options = strict_options();
    for (source, expected) in [
        ("Сервр недоступен.", "Сервер"),
        ("Сревер недоступен.", "Сервер"),
        ("Шопот слышен.", "Шёпот"),
        ("Жолтый цвет.", "Жёлтый"),
        ("Чорный цвет.", "Чёрный"),
        ("Щолкать пальцами.", "Щёлкать"),
    ] {
        let issues = checker
            .check_with_options(source, &options)
            .unwrap()
            .into_issues();
        let issue = issues
            .iter()
            .find(|issue| issue.rule_id == "ru.orthography.cyrillic_lexicon_typo_basic")
            .expect("indexed spelling issue");
        assert_eq!(issue.replacement.as_deref(), Some(expected));
        assert!(issue.proof.as_ref().is_some_and(|proof| {
            proof.confidence() == orthos::SyntaxConfidence::Strong.into()
        }));
        let checked = checker.check_with_options(source, &options).unwrap();
        let fixed = apply_verified_issue_replacements(source, checked.checked_issues());
        assert_eq!(fixed.text(), source.replacen(source.split_whitespace().next().unwrap(), expected, 1));
    }
}

#[test]
fn curated_spelling_alias_targets_exist_in_project_morphology() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let aliases = std::fs::read_to_string(root.join("data/lexicon/cyrillic_typo_aliases.tsv"))
        .unwrap();
    let morph = MorphLexicon::demo();
    let mut seen = BTreeSet::new();
    for line in aliases.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (typo, canonical) = line.split_once('\t').expect("alias row");
        assert!(seen.insert(typo), "duplicate typo alias: {typo}");
        assert!(
            !morph.analyze(canonical).is_empty(),
            "alias target missing from morphology: {typo} -> {canonical}"
        );
    }
    assert!(!seen.is_empty());
}

#[test]
fn generic_one_edit_spelling_does_not_guess_unknown_valid_words() {
    let ids = rule_ids(
        "Словосочетание потому что входит в список союзов. Пакет доступен. Процесс выходит штатно.",
    );
    assert!(
        !ids.contains("ru.orthography.cyrillic_lexicon_typo_basic"),
        "generic one-edit spelling guess leaked into practical diagnostics: {ids:?}"
    );
}
