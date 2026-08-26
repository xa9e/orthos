    #[test]
    fn curated_ne_opposition_pairs_split_fused_ne() {
        let r = rule(Detector::NeOppositionBasic {
            oppositions: vec!["правда=>ложь".into(), "громко=>тихо".into()],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "правда\tправда\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             ложь\tложь\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             громко\tгромко\tADVB\tindecl\n\
             тихо\tтихо\tADVB\tindecl\n",
        );
        for (text, replacement) in [
            ("Неправда, а ложь", "Не правда"),
            ("Негромко, а тихо", "Не громко"),
            ("Неложь, а правда", "Не ложь"),
            ("Нетихо, а громко", "Не тихо"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
            assert_eq!(issues[0].replacement.as_deref(), Some(replacement));
            assert!(issues[0].proof.as_ref().unwrap().is_actionable());
        }
    }

    #[test]
    fn ne_opposition_abstains_without_curated_semantic_pair() {
        let r = rule(Detector::NeOppositionBasic {
            oppositions: vec!["большой=>маленький".into()],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "большой\tбольшой\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             маленький\tмаленький\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             уютный\tуютный\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n",
        );
        let invalid = AnalysisContext::new("Небольшой, а маленький", &morph);
        assert_eq!(run_detector(&r, &ctx(&invalid)).unwrap().len(), 1);
        let abstain = AnalysisContext::new("Небольшой, а уютный", &morph);
        assert!(run_detector(&r, &ctx(&abstain)).unwrap().is_empty());
    }

    #[test]
    fn participle_opposition_expanded_requires_curated_verb_pair_and_shared_head() {
        let r = rule(Detector::NeParticipleOppositionExpanded {
            oppositions: vec!["принять=>отклонить".into()],
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "принятый\tпринять\tPRTF\tgender=masc|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             отклонённый\tотклонить\tPRTF\tgender=masc|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             подписанный\tподписать\tPRTF\tgender=masc|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             проект\tпроект\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             заявка\tзаявка\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Непринятый, а отклонённый проект", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some("Не принятый"));

        for text in [
            "Непринятый проект",
            "Непринятый, а подписанный проект",
            "Непринятый, а отклонённый заявка",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }
