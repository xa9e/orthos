    #[test]
    fn nn_single_n_is_doubled_for_unambiguous_full_passive_participle() {
        let r = rule(Detector::FullParticipleDoubleNBasic {
            safe_replacements: vec![],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "покрашенный\tпокрасить\tPRTF\tgender=masc|number=sing|case=nom|adj_form=full|tense=past|voice=pass|aspect=perf\n\
             пол\tпол\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Покрашеный пол", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some("Покрашенный"));
        assert!(issues[0].proof.as_ref().unwrap().is_actionable());
    }

    #[test]
    fn nn_selected_participle_suffix_classes_are_autofixable_when_morphology_is_clear() {
        let r = rule(Detector::FullParticipleDoubleNBasic {
            safe_replacements: vec![],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "маринованный\tмариновать\tPRTF\tgender=masc|number=sing|case=nom|adj_form=full|tense=past|voice=pass|aspect=impf\n\
             решённый\tрешить\tPRTF\tgender=masc|number=sing|case=nom|adj_form=full|tense=past|voice=pass|aspect=perf\n",
        );
        for (text, replacement) in [
            ("Маринованый", "Маринованный"),
            ("Решёный", "Решённый"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
            assert_eq!(issues[0].replacement.as_deref(), Some(replacement));
        }
    }

    #[test]
    fn nn_dependent_phrase_disambiguates_participle_from_full_adjective() {
        let r = rule(Detector::FullParticipleDoubleNBasic {
            safe_replacements: vec![],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "крашенный\tкрасить\tPRTF\tgender=masc|number=sing|case=nom|adj_form=full|tense=past|voice=pass|aspect=impf\n\
             крашенный\tкрашенный\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             мной\tя\tNPRO\tnumber=sing|case=ins\n\
             пол\tпол\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Крашеный мной пол", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some("Крашенный"));
    }

    #[test]
    fn nn_prepositional_dependency_disambiguates_participle_from_full_adjective() {
        let r = rule(Detector::FullParticipleDoubleNBasic {
            safe_replacements: vec![],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "прочитанная\tпрочитать\tPRTF\tgender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass|aspect=perf\n\
             прочитанная\tпрочитанный\tADJF\tgender=fem|number=sing|case=nom|adj_form=full\n\
             до\tдо\tPREP\tindecl\n\
             конца\tконец\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
             книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Прочитаная до конца книга", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some("Прочитанная"));
        assert!(issues[0].proof.as_ref().unwrap().facts().iter().any(|fact| {
            fact.key == "dependent_kind" && fact.value == "prepositional"
        }));
    }

    #[test]
    fn nn_ambiguous_candidate_without_proven_dependency_is_ignored() {
        let r = rule(Detector::FullParticipleDoubleNBasic {
            safe_replacements: vec![],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "крашенный\tкрасить\tPRTF\tgender=masc|number=sing|case=nom|adj_form=full|voice=pass\n\
             крашенный\tкрашенный\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             пол\tпол\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Крашеный пол", &morph);
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn nn_known_verbal_adjectives_and_short_forms_are_negative() {
        let r = rule(Detector::FullParticipleDoubleNBasic {
            safe_replacements: vec![],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "крашеный\tкрашеный\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             жареная\tжареный\tADJF\tgender=fem|number=sing|case=nom|adj_form=full\n\
             выполнена\tвыполнить\tPRTS\tgender=fem|number=sing|adj_form=short|voice=pass\n\
             воспитанна\tвоспитанный\tADJS\tgender=fem|number=sing|adj_form=short\n",
        );
        for text in ["Крашеный пол", "Жареная картошка", "Работа выполнена", "Она воспитанна"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn nn_lexicalized_known_words_and_non_participial_suffixes_are_negative() {
        let r = rule(Detector::FullParticipleDoubleNBasic {
            safe_replacements: vec![],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "учёный\tучёный\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             мороженое\tмороженое\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n\
             длинный\tдлинный\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n",
        );
        for text in ["Учёный выступил", "Мороженое растаяло", "Длиный путь"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn nn_explicit_lexical_safe_list_is_exact_and_autofixable() {
        let r = rule(Detector::FullParticipleDoubleNBasic {
            safe_replacements: vec!["желаный=>желанный".into()],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv("");
        let analysis = AnalysisContext::new("Желаный результат", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some("Желанный"));
    }

    #[test]
    fn nn_multiple_morphological_candidates_force_abstention() {
        let r = rule(Detector::FullParticipleDoubleNBasic {
            safe_replacements: vec![],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "раненный\tранить\tPRTF\tgender=masc|number=sing|case=nom|adj_form=full|voice=pass\n\
             ранненый\tраннить\tPRTF\tgender=masc|number=sing|case=nom|adj_form=full|voice=pass\n",
        );
        let analysis = AnalysisContext::new("Раненый", &morph);
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn nn_technical_spans_are_never_touched() {
        let r = rule(Detector::FullParticipleDoubleNBasic {
            safe_replacements: vec!["желаный=>желанный".into()],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv("");
        let analysis = AnalysisContext::new("`желаный`", &morph);
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }
