    #[test]
    fn analysis_context_caches_token_views() {
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("Привет, мир", &morph);

        assert!(!analysis.summary().tokens_cached);
        let first = analysis.tokens().as_ptr();
        let second = analysis.tokens().as_ptr();
        assert_eq!(first, second);
        assert!(analysis.summary().tokens_cached);

        let words = analysis.word_tokens();
        assert_eq!(words.len(), 2);
        assert!(analysis.summary().word_tokens_cached);
        assert!(!analysis.summary().morphosyntax_cached);

        let first_morphosyntax = analysis.morphosyntax() as *const _;
        let second_morphosyntax = analysis.morphosyntax() as *const _;
        assert_eq!(first_morphosyntax, second_morphosyntax);
        assert!(analysis.summary().morphosyntax_cached);
    }

    #[test]
    fn analysis_context_reuses_morph_analysis_per_surface_token() {
        let morph = CountingMorphAnalyzer::demo();
        let analysis = AnalysisContext::new("согласно приказа согласно приказа", &morph);

        let _ = analysis.fact_store();
        let after_fact_store = morph.calls();
        let _ = analysis.morphosyntax();

        assert_eq!(after_fact_store, 2);
        assert_eq!(morph.calls(), after_fact_store);
    }

    #[test]
    fn detects_tsya_contexts() {
        let r = rule(Detector::TsyaHeuristic {
            infinitive_triggers: vec!["надо".into()],
            finite_subjects: vec!["он".into()],
            message: "x".into(),
        });
        let text = "надо учится";
        let morph = MorphLexicon::parse_tsv(
            "учиться\tучиться\tVERB\tverb_form=infinitive|aspect=imperf\n",
        );
        let analysis = AnalysisContext::new(text, &morph);
        assert_eq!(run_detector(&r, &ctx(&analysis)).unwrap().len(), 1);
    }

    #[test]
    fn repeated_word_ignores_transcription_symbols_and_line_boundaries() {
        assert!(repeated_word_surface_is_actionable("дом"));
        assert!(!repeated_word_surface_is_actionable("t"));
        assert!(!repeated_word_surface_is_actionable("я"));

        let rule = rule(Detector::RepeatedWord {
            message: "x".into(),
        });
        let morph = MorphLexicon::empty();
        for text in ["t t’", "Ha Ha Tonka", "История\nИстория продолжается"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
        let analysis = AnalysisContext::new("История история продолжается", &morph);
        assert_eq!(run_detector(&rule, &ctx(&analysis)).unwrap().len(), 1);
    }

    #[test]
    fn terminal_punctuation_before_closing_delimiters_is_complete() {
        for text in [
            "Он спросил: «что делать дальше?»",
            r#"Он сказал: "Готово!""#,
            "Он уточнил (точно?).",
        ] {
            assert!(text_has_sentence_terminal(text), "{text}");
        }
        for text in ["Он сказал: «готово»", "Он уточнил (точно)"] {
            assert!(!text_has_sentence_terminal(text), "{text}");
        }
    }

    #[test]
    fn detects_basic_pol_compound_spacing() {
        let r = rule(Detector::PolCompoundHyphenMissing { message: "x".into() });
        let text = "пол яблока и пол чайной ложки";
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("пол-яблока"));
    }

    #[test]
    fn tsya_context_does_not_cross_line_boundaries() {
        let r = rule(Detector::TsyaHeuristic {
            infinitive_triggers: vec!["надо".into()],
            finite_subjects: vec!["он".into()],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "учиться\tучиться\tVERB\tverb_form=infinitive|aspect=imperf\n\
             учится\tучиться\tVERB\tverb_form=finite|person=3|number=sing|tense=pres|mood=ind|aspect=imperf\n",
        );
        for text in ["надо\nучится", "он\nучиться", "надо\r\nучится"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text:?}");
        }
        for text in ["надо учится", "он учиться"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert_eq!(run_detector(&r, &ctx(&analysis)).unwrap().len(), 1, "{text:?}");
        }
    }

    #[test]
    fn tsya_context_requires_morphologically_valid_corrected_form() {
        let r = rule(Detector::TsyaHeuristic {
            infinitive_triggers: vec!["надо".into()],
            finite_subjects: vec!["он".into(), "они".into(), "я".into()],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "учиться\tучиться\tVERB\tverb_form=infinitive|aspect=imperf\n\
             учится\tучиться\tVERB\tverb_form=finite|person=3|number=sing|tense=pres|mood=ind|aspect=imperf\n",
        );
        for (text, replacement) in [
            ("надо учится", "учиться"),
            ("он учиться", "учится"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(replacement));
        }
        for text in ["они учиться", "я учиться", "надо блаботся"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn tsya_accepts_native_finite_features_but_not_untyped_or_nonfinite_verbs() {
        let r = rule(Detector::TsyaHeuristic {
            infinitive_triggers: vec!["надо".into()],
            finite_subjects: vec!["он".into(), "они".into()],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(concat!(
            "решил\tрешить\tVERB\tVERB|sing|past|masc|indc\n",
            "учиться\tучиться\tVERB\tINFN|imperf\n",
            "учится\tучиться\tVERB\tVERB|sing|3per|pres|indc\n",
            "планирует\tпланировать\tVERB\tVERB\n",
            "решая\tрешать\tGRND\tverb_form=gerund\n",
        ));
        for (text, replacement) in [
            ("решил снова учится", "учиться"),
            ("он снова учиться", "учится"),
            ("надо учится", "учиться"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
            assert_eq!(issues[0].replacement.as_deref(), Some(replacement), "{text}");
        }
        for text in ["планирует учится", "решая учится", "они учиться", "он учиться не решил", "решил\nучится"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn tsya_modal_conjunction_homonym_requires_local_subject() {
        let r = rule(Detector::TsyaHeuristic {
            infinitive_triggers: vec![],
            finite_subjects: vec![],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(concat!(
            "это\tэто\tNPRO\tneut|sing|nomn\n",
            "может\tмочь\tVERB\tVERB|sing|3per|pres|indc\n",
            "может\tможет\tCONJ\tCONJ\n",
            "случиться\tслучиться\tVERB\tINFN|perf\n",
        ));
        let analysis = AnalysisContext::new("Это может случится", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some("случиться"));
        for text in ["Может случится", "Завтра может случится", "Это, может, случится", "Это\nможет случится", "Это может случится ли"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }
