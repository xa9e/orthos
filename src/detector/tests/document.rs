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
    fn demonstrative_to_complements_are_not_hyphenated_as_clitics() {
        let r = rule(Detector::CliticHyphenMissing {
            group: "emphatic_to_pronoun_seed".into(),
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "то\tтот\tADJF\tgender=neut|number=sing|case=nom|adj_form=full\n\\
             то\tтот\tADJF\tgender=neut|number=sing|case=acc|adj_form=full\n\\
             то\tто\tPRCL\tindecl\n\\
             что\tчто\tCONJ\tindecl\n\\
             о\tо\tPREP\tindecl\n\\
             чём\tчто\tNPRO\tcase=prep|gender=neut|number=sing\n\\
             чем\tчто\tNPRO\tcase=ins|gender=neut|number=sing\n\\
             кем\tкто\tNPRO\tcase=ins|gender=masc|number=sing\n\\
             которым\tкоторый\tADJF\tcase=ins|gender=neut|number=sing|adj_form=full\n\\
             каким\tкакой\tADJF\tcase=ins|gender=neut|number=sing|adj_form=full\n\\
             же\tже\tPRCL\tindecl\n\\
             самое\tсамый\tADJF\tgender=neut|number=sing|case=nom|adj_form=full\n\\
             место\tместо\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n",
        );

        for text in [
            "Это то, что его беспокоит.",
            "Это то что его беспокоит.",
            "Это то, о чём я говорил.",
            "Это то, чем он стал.",
            "Это то чем он стал.",
            "Это то, кем он был.",
            "Это то, которым я пользуюсь.",
            "Это то, каким я был.",
            "Это то где я живу.",
            "Это то, куда я направляюсь.",
            "Это то же самое.",
            "Это то самое место.",
            "Это то место.",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert!(issues.is_empty(), "{text}: {issues:?}");
        }

        for (text, replacement) in [
            ("Это то я и хотел сказать.", "Это-то"),
            ("Он то как раз понял.", "Он-то"),
            ("Он то в этом разбирается.", "Он-то"),
            ("Он то что сказал?", "Он-то"),
            ("Это то как раз понятно.", "Это-то"),
            ("Это то, если честно, неожиданно.", "Это-то"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
            assert_eq!(issues[0].replacement.as_deref(), Some(replacement));
        }

        let demo = MorphLexicon::demo();
        for text in [
            "Это то, что его беспокоит.",
            "Это то же самое.",
            "Это то самое место.",
            "Он то место уже видел.",
            "Это то, каким я был.",
            "Это то,\nчто его беспокоит.",
            "Это то\nсамое место.",
            "Это то,\r\nо чём я говорил.",
            "Это то, о\nчём я говорил.",
        ] {
            for lexicon in [&demo, &morph] {
                let analysis = AnalysisContext::new(text, lexicon);
                assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
            }
        }

        for (text, replacement) in [
            ("Он то\nкак раз понял.", "Он-то"),
            ("Это то как\nраз понятно.", "Это-то"),
            ("Он то\n\nместо уже видел.", "Он-то"),
            ("Он то\r\n \r\nместо уже видел.", "Он-то"),
            ("Он то\r\rместо уже видел.", "Он-то"),
        ] {
            for lexicon in [&demo, &morph] {
                let analysis = AnalysisContext::new(text, lexicon);
                let issues = run_detector(&r, &ctx(&analysis)).unwrap();
                assert_eq!(issues.len(), 1, "{text}: {issues:?}");
                assert_eq!(issues[0].replacement.as_deref(), Some(replacement));
            }
        }
    }

    #[test]
    fn emphatic_to_preserves_idioms_and_alternating_conjunctions() {
        let r = rule(Detector::CliticHyphenMissing {
            group: "emphatic_to_pronoun_seed".into(),
            message: "x".into(),
        });
        let morph = MorphLexicon::demo();
        for text in [
            "Я то и дело проверял почту.",
            "Он то и дело возвращался.",
            "Он то смеялся, то плакал.",
            "Они то приходили, то уходили.",
            "Я то читаю, то пишу.",
            "Мы то в Москве, то в Петербурге.",
            "Он то ли спит, то ли притворяется.",
            "Он то молчал, то вдруг начинал говорить.",
            "Он то смеялся,\r\nто плакал.",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
        for text in [
            "Он то пришёл, а я остался.",
            "Я то и сам это знаю.",
            "Я то и не думал об этом.",
            "Он то ликует, а остальные молчат.",
            "Он то понял. То было вчера.",
            "Он то, конечно, прав.",
            "Он то понял, то есть разобрался.",
            "Он то понял,\n\nто было вчера.",
            "Он то понял; то было вчера.",
            "Он то ли это сделал?",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
        }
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
