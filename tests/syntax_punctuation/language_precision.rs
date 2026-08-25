#[test]
fn introductory_possible_short_predicate_does_not_get_false_comma() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "возможно\tвозможно\tADVB\tindecl\n\
         возможно\tвозможный\tADJS\tgender=neut|number=sing|adj_form=short\n\
         решение\tрешение\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n\
         решение\tрешение\tNOUN\tgender=neut|number=sing|case=acc|animacy=inan\n\
         проблемы\tпроблема\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
         готово\tготовый\tADJS\tgender=neut|number=sing|adj_form=short\n",
    );
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let predicate = checker
        .check_with_options("Возможно решение проблемы.", &strict_options())
        .unwrap();
    assert!(
        predicate
            .issues()
            .iter()
            .all(|issue| { issue.rule_id != "ru.punctuation.introductory_phrase_comma_basic" })
    );

    let introductory = checker
        .check_with_options("Возможно решение уже готово.", &strict_options())
        .unwrap();
    assert!(
        introductory
            .issues()
            .iter()
            .any(|issue| { issue.rule_id == "ru.punctuation.introductory_phrase_comma_basic" })
    );
}

#[test]
fn subordinator_detector_blocks_complex_conjunction_and_optional_question_junctions() {
    for text in [
        "Он не то чтобы устал.",
        "Что если он придёт?",
        "А что если он придёт?",
        "Он сказал что если будет дождь, то останется.",
    ] {
        let result = checker()
            .check_with_options(text, &strict_options())
            .unwrap();
        let issues = result
            .issues()
            .iter()
            .filter(|issue| issue.rule_id == "ru.punctuation.comma_before_subordinator_basic")
            .collect::<Vec<_>>();
        if text.starts_with("Он сказал") {
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
            assert_eq!(issues[0].excerpt, text);
            assert_eq!(issues[0].replacement.as_deref(), Some(", что"));
        } else {
            assert!(issues.is_empty(), "{text}: {issues:?}");
        }
    }

    for text in [
        "Я знаю что он придёт.",
        "Он сказал что если будет дождь, останется.",
    ] {
        let result = checker()
            .check_with_options(text, &strict_options())
            .unwrap();
        assert!(
            result
                .issues()
                .iter()
                .any(|issue| { issue.rule_id == "ru.punctuation.comma_before_subordinator_basic" }),
            "{text}: {:?}",
            result.issues()
        );
    }
}

#[test]
fn initial_gerund_uses_subject_predicate_contract_when_verb_form_tag_is_absent() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "улыбаясь\tулыбаться\tGRND\tverb_form=gerund|aspect=imperf\n\
         он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
         вошёл\tвойти\tVERB\tgender=masc|number=sing|tense=past|mood=ind|aspect=perf\n\
         закончив\tзакончить\tGRND\tverb_form=gerund|aspect=perf\n\
         работу\tработа\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
         ушёл\tуйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind|aspect=perf\n",
    );
    let checker = Checker::with_morph_lexicon(corpus, morph);
    for text in ["Улыбаясь он вошёл.", "Закончив работу он ушёл."]
    {
        let result = checker.check_with_options(text, &strict_options()).unwrap();
        let issue = result
            .issues()
            .iter()
            .find(|issue| issue.rule_id == "ru.punctuation.initial_gerund_comma_basic")
            .unwrap_or_else(|| {
                panic!(
                    "missing gerund comma issue for {text}: {:?}",
                    result.issues()
                )
            });
        assert_eq!(issue.replacement.as_deref(), Some(", "));
        assert!(
            issue
                .proof
                .as_ref()
                .is_some_and(|proof| proof.is_actionable())
        );
    }
}

#[test]
fn initial_subordinate_comma_supports_two_proven_finite_clauses_without_to() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "когда\tкогда\tCONJ\tindecl\n\
         если\tесли\tCONJ\tindecl\n\
         сеть\tсеть\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
         сеть\tсеть\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
         система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
         работает\tработать\tVERB\tnumber=sing|person=3|tense=pres|mood=ind|aspect=imperf\n\
         отвечает\tотвечать\tVERB\tnumber=sing|person=3|tense=pres|mood=ind|aspect=imperf\n",
    );
    let checker = Checker::with_morph_lexicon(corpus, morph);
    for text in [
        "Когда сеть работает система отвечает.",
        "Если сеть работает система отвечает.",
    ] {
        let result = checker.check_with_options(text, &strict_options()).unwrap();
        let issue = result
            .issues()
            .iter()
            .find(|issue| issue.rule_id == "ru.punctuation.initial_subordinate_clause_comma")
            .unwrap_or_else(|| {
                panic!(
                    "missing initial subordinate comma for {text}: {:?}",
                    result.issues()
                )
            });
        assert_eq!(issue.replacement.as_deref(), Some(", "));
        assert!(
            issue
                .proof
                .as_ref()
                .is_some_and(|proof| proof.is_actionable())
        );
    }
}

#[test]
fn initial_subordinate_comma_supports_proven_inverted_subordinate_subject() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "когда\tкогда\tCONJ\tindecl\n\
         заработала\tзаработать\tVERB\tgender=fem|number=sing|tense=past|mood=ind|aspect=perf\n\
         сеть\tсеть\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
         сеть\tсеть\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
         система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
         ожила\tожить\tVERB\tgender=fem|number=sing|tense=past|mood=ind|aspect=perf\n",
    );
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let result = checker
        .check_with_options("Когда заработала сеть система ожила.", &strict_options())
        .unwrap();
    let issue = result
        .issues()
        .iter()
        .find(|issue| issue.rule_id == "ru.punctuation.initial_subordinate_clause_comma")
        .expect("missing comma issue");
    assert_eq!(issue.replacement.as_deref(), Some(", "));
    assert!(
        issue
            .proof
            .as_ref()
            .is_some_and(|proof| proof.is_actionable())
    );
}

#[test]
fn homogeneous_subordinate_comma_uses_shared_parent_clause_graph() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "я\tя\tNPRO\tnumber=sing|case=nom|person=1\n\
         знаю\tзнать\tVERB\ttran|number=sing|person=1|tense=pres|mood=ind|verb_form=finite\n\
         он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
         сказал\tсказать\tVERB\ttran|gender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n\
         придёт\tприйти\tVERB\tnumber=sing|person=3|tense=futr|mood=ind|verb_form=finite\n\
         встреча\tвстреча\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
         состоится\tсостояться\tVERB\tnumber=sing|person=3|tense=futr|mood=ind|verb_form=finite\n",
    );
    let checker = Checker::with_morph_lexicon(corpus, morph);

    let dirty = checker
        .check_with_options(
            "Я знаю, что он придёт, и что встреча состоится.",
            &strict_options(),
        )
        .unwrap();
    let issue = dirty
        .issues()
        .iter()
        .find(|issue| {
            issue.rule_id == "ru.punctuation.no_comma_between_homogeneous_subordinate_clauses"
        })
        .expect("homogeneous subordinate comma issue");
    assert_eq!(issue.replacement.as_deref(), Some(""));
    assert!(issue
        .proof
        .as_ref()
        .is_some_and(|proof| proof.is_actionable()));

    for clean in [
        "Я знаю, что он придёт и что встреча состоится.",
        "Он сказал, что он придёт, и я знаю, что встреча состоится.",
    ] {
        let result = checker
            .check_with_options(clean, &strict_options())
            .unwrap();
        assert!(
            result.issues().iter().all(|issue| {
                issue.rule_id
                    != "ru.punctuation.no_comma_between_homogeneous_subordinate_clauses"
            }),
            "unexpected homogeneous-subordinate issue for {clean}: {:?}",
            result.issues()
        );
    }
}

#[test]
fn conjunction_junction_comma_uses_nested_clause_graph_and_correlative() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
         сказал\tсказать\tVERB\ttran|gender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n\
         будет\tбыть\tVERB\tnumber=sing|person=3|tense=futr|mood=ind|verb_form=finite\n\
         дождь\tдождь\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
         встречу\tвстреча\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
         перенесут\tперенести\tVERB\tnumber=plur|person=3|tense=futr|mood=ind|verb_form=finite\n",
    );
    let checker = Checker::with_morph_lexicon(corpus, morph);

    let dirty = checker
        .check_with_options(
            "Он сказал, что если будет дождь, встречу перенесут.",
            &strict_options(),
        )
        .unwrap();
    let issue = dirty
        .issues()
        .iter()
        .find(|issue| issue.rule_id == "ru.punctuation.conjunction_junction_comma")
        .expect("conjunction-junction comma issue");
    assert_eq!(issue.replacement.as_deref(), Some(", "));
    assert!(issue
        .proof
        .as_ref()
        .is_some_and(|proof| proof.is_actionable()));

    for clean in [
        "Он сказал, что, если будет дождь, встречу перенесут.",
        "Он сказал, что если будет дождь, то встречу перенесут.",
    ] {
        let result = checker
            .check_with_options(clean, &strict_options())
            .unwrap();
        assert!(
            result
                .issues()
                .iter()
                .all(|issue| issue.rule_id != "ru.punctuation.conjunction_junction_comma"),
            "unexpected conjunction-junction issue for {clean}: {:?}",
            result.issues()
        );
    }
}
