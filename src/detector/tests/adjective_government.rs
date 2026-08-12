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
