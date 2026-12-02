    #[test]
    fn short_adjective_government_detects_and_fixes_direct_case() {
        let r = rule(Detector::ShortAdjectiveGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "рад\tрад\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             встречу\tвстретить\tVERB\tnumber=sing|person=1|tense=futr|verb_form=finite\n\
             встречу\tвстреча\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             встрече\tвстреча\tNOUN\tgender=fem|number=sing|case=dat|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("рад встречу", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("рад встрече"));
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::GovernmentConflict)
        );
    }

    #[test]
    fn short_adjective_government_is_silent_on_valid_case() {
        let r = rule(Detector::ShortAdjectiveGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "рад\tрад\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             встрече\tвстреча\tNOUN\tgender=fem|number=sing|case=dat|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("рад встрече", &morph);

        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn short_adjective_government_fix_inflects_whole_nominal_group() {
        let r = rule(Detector::ShortAdjectiveGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "доволен\tдовольный\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             новый\tновый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full|degree=pos\n\
             новым\tновый\tADJ\tgender=masc|number=sing|case=ins|adj_form=full|degree=pos\n\
             проекту\tпроект\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n\
             проектом\tпроект\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("доволен новый проекту", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].replacement.as_deref(),
            Some("доволен новым проектом")
        );
    }

    #[test]
    fn short_adjective_government_preserves_postverbal_subject() {
        let r = rule(Detector::ShortAdjectiveGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "полон\tполный\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             зал\tзал\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("полон зал", &morph);

        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }


    #[test]
    fn short_adjective_prepositional_government_narrows_ambiguous_preposition() {
        let r = rule(Detector::ShortAdjectiveGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "уверен\tуверенный\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             в\tв\tPREP\tindecl\n\
             проект\tпроект\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
             проекте\tпроект\tNOUN\tgender=masc|number=sing|case=prep|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("уверен в проект", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("уверен в проекте"));
        let proof = issues[0].proof.as_ref().expect("adjective government proof");
        assert_eq!(proof.kind(), DiagnosticProofKind::GovernmentConflict);
        assert!(proof.facts().iter().any(|fact| {
            fact.key == "model_preposition" && fact.value == "в"
        }));
        assert!(proof.facts().iter().any(|fact| {
            fact.key == "model_adjective_complement_kind"
                && fact.value == "PrepositionalObject"
        }));
    }

    #[test]
    fn short_adjective_prepositional_government_is_silent_on_valid_case() {
        let r = rule(Detector::ShortAdjectiveGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "уверен\tуверенный\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             в\tв\tPREP\tindecl\n\
             проекте\tпроект\tNOUN\tgender=masc|number=sing|case=prep|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("уверен в проекте", &morph);

        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn short_adjective_prepositional_government_requires_the_modeled_preposition() {
        let r = rule(Detector::ShortAdjectiveGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "уверен\tуверенный\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             на\tна\tPREP\tindecl\n\
             проекте\tпроект\tNOUN\tgender=masc|number=sing|case=prep|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("уверен на проекте", &morph);

        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn short_adjective_prepositional_government_inflects_whole_group() {
        let r = rule(Detector::ShortAdjectiveGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "уверен\tуверенный\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             в\tв\tPREP\tindecl\n\
             новый\tновый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full|degree=pos\n\
             новом\tновый\tADJ\tgender=masc|number=sing|case=prep|adj_form=full|degree=pos\n\
             проектом\tпроект\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n\
             проекте\tпроект\tNOUN\tgender=masc|number=sing|case=prep|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("уверен в новый проектом", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].replacement.as_deref(),
            Some("уверен в новом проекте")
        );
    }

    #[test]
    fn expanded_adjective_government_detects_prepositional_case_and_fixes_group() {
        let r = rule(Detector::AdjectiveGovernmentExpandedBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "совместим\tсовместимый\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             с\tс\tPREP\tindecl\n\
             проекту\tпроект\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n\
             проектом\tпроект\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("совместим с проекту", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("совместим с проектом"));
        let proof = issues[0].proof.as_ref().expect("expanded adjective proof");
        assert_eq!(proof.kind(), DiagnosticProofKind::GovernmentConflict);
        assert!(proof.facts().iter().any(|fact| {
            fact.key == "model_source_id"
                && fact.value == "project.adjective_government_expanded_seed"
        }));
    }

    #[test]
    fn expanded_adjective_government_does_not_confuse_capable_infinitive_frame() {
        let r = rule(Detector::AdjectiveGovernmentExpandedBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "способен\tспособный\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             выполнить\tвыполнить\tVERB\tverb_form=infinitive\n",
        );
        let analysis = AnalysisContext::new("способен выполнить", &morph);

        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn expanded_adjective_government_requires_unambiguous_short_adjective_pos() {
        let r = rule(Detector::AdjectiveGovernmentExpandedBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "совместим\tсовместимый\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             совместим\tсовместим\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             с\tс\tPREP\tindecl\n\
             проекту\tпроект\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("совместим с проекту", &morph);

        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn adjective_government_rules_are_isolated_by_model_source() {
        let legacy = rule(Detector::ShortAdjectiveGovernmentBasic { message: "x".into() });
        let expanded = rule(Detector::AdjectiveGovernmentExpandedBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "готов\tготовый\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             совместим\tсовместимый\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             к\tк\tPREP\tindecl\n\
             с\tс\tPREP\tindecl\n\
             проекту\tпроект\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n\
             проектом\tпроект\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n",
        );
        let expanded_analysis = AnalysisContext::new("совместим с проекту", &morph);
        assert!(run_detector(&legacy, &ctx(&expanded_analysis)).unwrap().is_empty());

        let legacy_analysis = AnalysisContext::new("готов к проектом", &morph);
        assert!(run_detector(&expanded, &ctx(&legacy_analysis)).unwrap().is_empty());
    }

    #[test]
    fn shared_adjective_passive_participle_valency_preserves_ambiguity() {
        let r = rule(Detector::ShortAdjectiveGovernmentBasic { message: "x".into() });
        let common = concat!(
            "уверен\tуверенный\tADJS\tADJS|masc|sing|Qual\n",
            "уверен\tуверить\tPRTS\tPRTS|masc|sing|past|perf|pssv\n",
            "в\tв\tPREP\tindecl\n",
            "на\tна\tPREP\tindecl\n",
            "проект\tпроект\tNOUN\tmasc|sing|accs|inan\n",
            "проекте\tпроект\tNOUN\tmasc|sing|loct|inan\n",
            "новый\tновый\tADJF\tADJF|masc|sing|accs|inan\n",
            "новом\tновый\tADJF\tADJF|masc|sing|loct\n",
        );
        let morph = MorphLexicon::parse_tsv(common);
        for (text, expected) in [
            ("уверен в проект", "уверен в проекте"),
            ("уверен в новый проект", "уверен в новом проекте"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected));
        }
        for text in ["уверен в проекте", "уверен в новом проекте", "уверен на проект", "уверен\nв проект"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
        let competing = MorphLexicon::parse_tsv(&format!("{common}уверен\tуверен\tNOUN\tmasc|sing|nomn\n"));
        let analysis = AnalysisContext::new("уверен в проект", &competing);
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }
