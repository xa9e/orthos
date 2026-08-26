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
fn compound_i_requires_two_proven_finite_clause_cores() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
         отвечает\tотвечать\tVERB\tnumber=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
         воркер\tворкер\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
         читает\tчитать\tVERB\tnumber=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
         готов\tготовый\tADJ\tshort|gender=masc|number=sing\n\
         свободен\tсвободный\tADJ\tshort|gender=masc|number=sing\n",
    );
    let checker = Checker::with_morph_lexicon(corpus, morph);

    let finite = checker
        .check_with_options(
            "Сервис отвечает и воркер читает.",
            &strict_options(),
        )
        .expect("checker succeeds");
    assert!(finite.issues().iter().any(|issue| {
        issue.rule_id == "ru.punctuation.comma_between_compound_sentence_parts"
    }));

    let nonfinite = checker
        .check_with_options(
            "Сервис готов и воркер свободен.",
            &strict_options(),
        )
        .expect("checker succeeds");
    assert!(nonfinite.issues().iter().all(|issue| {
        issue.rule_id != "ru.punctuation.comma_between_compound_sentence_parts"
    }));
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

#[test]
fn strong_initial_subordinate_markers_use_clause_graph_boundary() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "схема\tсхема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
         изменилась\tизмениться\tVERB\tgender=fem|number=sing|tense=past|mood=ind|verb_form=finite\n\
         миграция\tмиграция\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
         выполняется\tвыполняться\tVERB\tgender=fem|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
         узел\tузел\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
         отвечает\tотвечать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
         оркестратор\tоркестратор\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
         считает\tсчитать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
         очередь\tочередь\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
         недоступна\tнедоступный\tADJ\tshort|gender=fem|number=sing\n\
         продюсер\tпродюсер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
         сохраняет\tсохранять\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n",
    );
    let checker = Checker::with_morph_lexicon(corpus, morph);
    for text in [
        "Поскольку схема изменилась миграция выполняется.",
        "Хотя узел отвечает оркестратор считает результат.",
        "Так как очередь недоступна продюсер сохраняет результат.",
    ] {
        let result = checker.check_with_options(text, &strict_options()).unwrap();
        assert!(result.issues().iter().any(|issue| {
            issue.rule_id == "ru.punctuation.initial_strong_subordinate_clause_comma_expanded"
                && issue.replacement.as_deref() == Some(", ")
        }), "missing expanded subordinate comma for {text}: {:?}", result.issues());
    }

    for clean in [
        "Поскольку схема изменилась, миграция выполняется.",
        "Хотя узел отвечает, оркестратор считает результат.",
        "Так как очередь недоступна, продюсер сохраняет результат.",
        "Хотя бы узел отвечает.",
    ] {
        let result = checker.check_with_options(clean, &strict_options()).unwrap();
        assert!(result.issues().iter().all(|issue| {
            issue.rule_id != "ru.punctuation.initial_strong_subordinate_clause_comma_expanded"
        }), "unexpected expanded subordinate comma for {clean}: {:?}", result.issues());
    }
}

#[test]
fn clause_coordination_keeps_common_scope_and_handles_adversatives_conservatively() {
    for clean in [
        "Когда сеть работает, сервис отвечает и воркер читает очередь.",
        "Это не сервер, а клиент.",
        "Сервис отвечает и читает очередь.",
    ] {
        let result = checker().check_with_options(clean, &strict_options()).unwrap();
        assert!(result.issues().iter().all(|issue| {
            issue.rule_id != "ru.punctuation.comma_between_compound_sentence_parts"
        }), "unexpected compound comma for {clean}: {:?}", result.issues());
    }

    for dirty in [
        "Кэш прогрелся но латентность осталась высокой.",
        "Реплика отстала зато primary продолжил запись.",
    ] {
        let result = checker().check_with_options(dirty, &strict_options()).unwrap();
        assert!(result.issues().iter().any(|issue| {
            issue.rule_id == "ru.punctuation.comma_before_adversative_conjunction_basic"
        }), "missing adversative comma for {dirty}: {:?}", result.issues());
    }

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "лидер\tлидер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
         сменился\tсмениться\tVERB\tgender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n\
         подписчики\tподписчик\tNOUN\tgender=masc|number=plur|case=nom|animacy=anim\n\
         продолжили\tпродолжить\tVERB\tnumber=plur|tense=past|mood=ind|verb_form=finite\n\
         реплика\tреплика\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
         отстала\tотстать\tVERB\tgender=fem|number=sing|tense=past|mood=ind|verb_form=finite\n\
         primary\tprimary\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
         продолжил\tпродолжить\tVERB\tgender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n\
         сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
         ответил\tответить\tVERB\tgender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n\
         воркер\tворкер\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
    );
    let checker = Checker::with_morph_lexicon(corpus, morph);
    for text in [
        "Лидер сменился а подписчики продолжили чтение.",
        "Реплика отстала зато primary продолжил запись.",
        "Сервис ответил но воркер продолжил чтение.",
    ] {
        let result = checker.check_with_options(text, &strict_options()).unwrap();
        let issue = result
            .issues()
            .iter()
            .find(|issue| issue.rule_id == "ru.punctuation.comma_before_adversative_conjunction_basic")
            .unwrap_or_else(|| panic!("missing model-supported adversative comma for {text}: {:?}", result.issues()));
        assert!(
            issue.proof.as_ref().is_some_and(|proof| proof.is_actionable()),
            "missing clause-coordination proof for {text}: {issue:?}"
        );
    }
}
