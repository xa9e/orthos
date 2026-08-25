    #[test]
    fn modified_collective_many_range_uses_proven_attributive_relation() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "пятеро\tпятеро\tNUMR\tcase=nom|Coll\tfive-coll\tfive-coll\n\
             пятеро\tпятеро\tNUMR\tcase=acc|animacy=inan|Coll\tfive-coll\tfive-coll\n\
             пять\tпять\tNUMR\tcase=nom\tfive-card\tfive-card\n\
             опытных\tопытный\tADJF\tnumber=plur|case=gen|adj_form=full\tadj\tadj\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n",
        );
        let analysis = AnalysisContext::new("Пятеро опытных женщин", &morph);
        let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some("Пять опытных женщин"));
        let proof = issues[0].proof.as_ref().expect("proof");
        assert!(proof.is_actionable());
        assert!(proof
            .facts()
            .iter()
            .any(|fact| fact.key == "modifier_head_compatibility"));
    }

    #[test]
    fn modified_collective_many_range_abstains_without_safe_shape() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "пятеро\tпятеро\tNUMR\tcase=nom|Coll\tfive-coll\tfive-coll\n\
             пятеро\tпятеро\tNUMR\tcase=acc|animacy=inan|Coll\tfive-coll\tfive-coll\n\
             опытных\tопытный\tADJF\tnumber=plur|case=gen|adj_form=full\tadj\tadj\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n\
             мужчин\tмужчина\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\tman\tman\n",
        );
        for text in [
            "Пятеро опытных мужчин",
            "Пятеро опытных\nженщин",
            "Пятеро, опытных женщин",
            "Пятеро опытных, женщин",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn modified_collective_many_range_supports_two_proven_modifiers() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "пятеро\tпятеро\tNUMR\tcase=nom|Coll\tfive-coll\tfive-coll\n\
             пятеро\tпятеро\tNUMR\tcase=acc|animacy=inan|Coll\tfive-coll\tfive-coll\n\
             опытных\tопытный\tADJF\tnumber=plur|case=gen|adj_form=full\tadj1\tadj1\n\
             красивых\tкрасивый\tADJF\tnumber=plur|case=gen|adj_form=full\tadj2\tadj2\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n",
        );
        let analysis = AnalysisContext::new("Пятеро опытных красивых женщин", &morph);
        let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(
            issues[0].replacement.as_deref(),
            Some("Пять опытных красивых женщин")
        );
        let proof = issues[0].proof.as_ref().expect("proof");
        assert!(proof
            .facts()
            .iter()
            .any(|fact| fact.key == "modifier_count" && fact.value == "2"));
    }

    #[test]
    fn modified_collective_two_to_four_preserves_genitive_plural_modifier_variant() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "двое\tдвое\tNUMR\tcase=nom|Coll\ttwo-coll\ttwo-coll\n\
             двое\tдвое\tNUMR\tcase=acc|animacy=inan|Coll\ttwo-coll\ttwo-coll\n\
             трое\tтрое\tNUMR\tcase=nom|Coll\tthree-coll\tthree-coll\n\
             трое\tтрое\tNUMR\tcase=acc|animacy=inan|Coll\tthree-coll\tthree-coll\n\
             четверо\tчетверо\tNUMR\tcase=nom|Coll\tfour-coll\tfour-coll\n\
             четверо\tчетверо\tNUMR\tcase=acc|animacy=inan|Coll\tfour-coll\tfour-coll\n\
             опытных\tопытный\tADJF\tnumber=plur|case=gen|adj_form=full\tadj\tadj\n\
             девушек\tдевушка\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\tgirl\tgirl\n\
             девушки\tдевушка\tNOUN\tgender=fem|number=sing|case=gen|animacy=anim\tgirl\tgirl\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n\
             женщины\tженщина\tNOUN\tgender=fem|number=sing|case=gen|animacy=anim\twoman\twoman\n",
        );
        for (text, replacement) in [
            ("Двое опытных девушек", "Две опытных девушки"),
            ("Трое опытных женщин", "Три опытных женщины"),
            ("Четверо опытных женщин", "Четыре опытных женщины"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
            assert_eq!(issues[0].replacement.as_deref(), Some(replacement), "{text}");
            assert!(issues[0].proof.as_ref().is_some_and(|proof| proof.is_actionable()));
        }
    }

    #[test]
    fn modified_collective_accepts_full_participle_as_bounded_modifier() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "пятеро\tпятеро\tNUMR\tcase=nom|Coll\tfive-coll\tfive-coll\n\
             пятеро\tпятеро\tNUMR\tcase=acc|animacy=inan|Coll\tfive-coll\tfive-coll\n\
             приглашённых\tпригласить\tPRTF\tnumber=plur|case=gen|adj_form=full|tense=past|voice=pass\tpart\tpart\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n",
        );
        let analysis = AnalysisContext::new("Пятеро приглашённых женщин", &morph);
        let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some("Пять приглашённых женщин"));
    }
