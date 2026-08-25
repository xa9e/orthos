#[test]
fn clause_coordination_model_drives_compound_comma_and_common_element_exception() {
    let cases = [
        (
            "Сервис отвечает и воркер читает очередь.",
            Some("ru.punctuation.comma_between_compound_sentence_parts"),
            None,
        ),
        ("Сервис отвечает и читает очередь.", None, None),
        (
            "Утром сервис отвечает и воркер читает очередь.",
            None,
            None,
        ),
        (
            "Утром сервис отвечает, и воркер читает очередь.",
            None,
            Some("ru.punctuation.no_comma_with_common_element_compound"),
        ),
        (
            "Утром похолодало, и пошёл снег.",
            None,
            Some("ru.punctuation.no_comma_with_common_element_compound"),
        ),
    ];

    for (text, required_insert, required_remove) in cases {
        let result = checker()
            .check_with_options(text, &strict_options())
            .expect("checker succeeds");
        let ids = result
            .issues()
            .iter()
            .map(|issue| issue.rule_id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            required_insert.is_some(),
            ids.contains(&"ru.punctuation.comma_between_compound_sentence_parts"),
            "compound comma mismatch for {text}: {ids:?}"
        );
        assert_eq!(
            required_remove.is_some(),
            ids.contains(&"ru.punctuation.no_comma_with_common_element_compound"),
            "common-element mismatch for {text}: {ids:?}"
        );
    }
}

#[test]
fn right_local_adverbial_does_not_inherit_left_initial_adverbial() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
         воркер\tворкер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
         отвечал\tотвечать\tVERB\tintr|gender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n\
         отдыхал\tотдыхать\tVERB\tintr|gender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n\
         вчера\tвчера\tADV\tdegree=pos\n\
         сегодня\tсегодня\tADV\tdegree=pos\n",
    );
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let result = checker
        .check_with_options(
            "Вчера сервис отвечал и сегодня воркер отдыхал.",
            &strict_options(),
        )
        .expect("checker succeeds");

    assert!(result.issues().iter().any(|issue| {
        issue.rule_id == "ru.punctuation.comma_between_compound_sentence_parts"
    }));
    assert!(result.issues().iter().all(|issue| {
        issue.rule_id != "ru.punctuation.no_comma_with_common_element_compound"
    }));
}


#[test]
fn inline_code_predicates_do_not_form_clause_coordination_across_markdown_prose() {
    let text = "Сканер сравнивает `сеть работает система отвечает` и `сеть → работает`, и показывает результат.";
    let result = checker()
        .check_with_options(text, &strict_options())
        .expect("checker succeeds");
    assert!(result.issues().iter().all(|issue| {
        issue.rule_id != "ru.punctuation.comma_between_compound_sentence_parts"
            && issue.rule_id != "ru.punctuation.no_comma_with_common_element_compound"
    }));
}
