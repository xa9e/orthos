    #[test]
    fn coordination_comma_detector_uses_punctuation_slots() {
        let r = rule(Detector::CoordinationCommaBasic { message: "x".into() });
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("быстрый точный анализатор", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::BoundarySuppression)
        );
        assert!(analysis.summary().fact_store_cached);
    }

    #[test]
    fn document_abbreviation_detector_uses_document_context() {
        let r = rule(Detector::DocumentAbbreviationExpansion { message: "x".into() });
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("ООН обновила доклад. ООН опубликовала приложение.", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::DocumentAbbreviation)
        );
    }

    #[test]
    fn document_style_detector_uses_document_context() {
        let r = rule(Detector::DocumentStyleConsistency { message: "x".into() });
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("# План\n- первый пункт\n* второй пункт", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::DocumentConsistency)
        );
    }

    #[test]
    fn detects_clitic_hyphen_missing_from_model() {
        let r = rule(Detector::CliticHyphenMissing {
            group: "emphatic_to_pronoun_seed".into(),
            message: "x".into(),
        });
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("он то понял", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("он-то"));
    }

    #[test]
    fn detects_negated_verbal_form_spacing() {
        let r = rule(Detector::NegatedVerbSpacingBasic { message: "x".into() });
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("он нехочет спорить", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("не хочет"));
    }
