    #[test]
    fn collective_numeral_detector_rejects_feminine_person_nouns_only() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "двое\tдвое\tNUMR\tcase=nom|Coll\ttwo-coll\ttwo-coll\n\
             двое\tдвое\tNUMR\tcase=acc|animacy=inan|Coll\ttwo-coll\ttwo-coll\n\
             трое\tтрое\tNUMR\tcase=nom|Coll\tthree-coll\tthree-coll\n\
             трое\tтрое\tNUMR\tcase=acc|animacy=inan|Coll\tthree-coll\tthree-coll\n\
             двоих\tдвое\tNUMR\tcase=gen|Coll\ttwo-coll\ttwo-coll\n\
             двоих\tдвое\tNUMR\tcase=acc|animacy=anim|Coll\ttwo-coll\ttwo-coll\n\
             двоих\tдвое\tNUMR\tcase=prep|Coll\ttwo-coll\ttwo-coll\n\
             две\tдва\tNUMR\tgender=fem|case=nom\ttwo-card\ttwo-card\n\
             две\tдва\tNUMR\tgender=fem|case=acc|animacy=inan\ttwo-card\ttwo-card\n\
             три\tтри\tNUMR\tcase=nom\tthree-card\tthree-card\n\
             три\tтри\tNUMR\tcase=acc|animacy=inan\tthree-card\tthree-card\n\
             девушек\tдевушка\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\tgirl\tgirl\n\
             девушек\tдевушка\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\tgirl\tgirl\n\
             девушки\tдевушка\tNOUN\tgender=fem|number=sing|case=gen|animacy=anim\tgirl\tgirl\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\twoman\twoman\n\
             женщины\tженщина\tNOUN\tgender=fem|number=sing|case=gen|animacy=anim\twoman\twoman\n\
             мужчин\tмужчина\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\tman\tman\n\
             мужчин\tмужчина\tNOUN\tgender=masc|number=plur|case=acc|animacy=anim\tman\tman\n\
             детей\tребёнок\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\tchild\tchild\n\
             детей\tребёнок\tNOUN\tgender=masc|number=plur|case=acc|animacy=anim\tchild\tchild\n\
             суток\tсутки\tNOUN\tnumber=plur|case=gen|animacy=inan|Pltm\tday\tday\n\
             коллег\tколлега\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim|Ms-f\tcolleague\tcolleague\n\
             девушка\tдевушка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\tgirl\tgirl\n",
        );

        for text in ["двое мужчин", "трое детей", "двое суток", "двое коллег"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }

        for (text, expected) in [
            ("двое девушек", "две девушки"),
            ("трое женщин", "три женщины"),
            ("Двое девушек", "Две девушки"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
            assert_eq!(
                issues[0].proof.as_ref().map(|proof| proof.kind()),
                Some(DiagnosticProofKind::QuantityConflict),
                "{text}"
            );
            assert!(issues[0].proof.as_ref().is_some_and(|proof| proof.is_actionable()));
        }

        for text in ["двое, девушек", "двое девушка"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn oblique_collective_numerals_preserve_case_for_feminine_person_nouns() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "двоих\tдвое\tNUMR\tcase=gen|Coll\ttwo-coll\ttwo-coll\n\
             двоих\tдвое\tNUMR\tcase=acc|animacy=anim|Coll\ttwo-coll\ttwo-coll\n\
             двоих\tдвое\tNUMR\tcase=prep|Coll\ttwo-coll\ttwo-coll\n\
             троих\tтрое\tNUMR\tcase=gen|Coll\tthree-coll\tthree-coll\n\
             троих\tтрое\tNUMR\tcase=acc|animacy=anim|Coll\tthree-coll\tthree-coll\n\
             троих\tтрое\tNUMR\tcase=prep|Coll\tthree-coll\tthree-coll\n\
             двоими\tдвое\tNUMR\tcase=ins|Coll\ttwo-coll\ttwo-coll\n\
             троими\tтрое\tNUMR\tcase=ins|Coll\tthree-coll\tthree-coll\n\
             двоим\tдвое\tNUMR\tcase=dat|Coll\ttwo-coll\ttwo-coll\n\
             девушек\tдевушка\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\tgirl\tgirl\n\
             девушек\tдевушка\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\tgirl\tgirl\n\
             девушках\tдевушка\tNOUN\tgender=fem|number=plur|case=prep|animacy=anim\tgirl\tgirl\n\
             девушками\tдевушка\tNOUN\tgender=fem|number=plur|case=ins|animacy=anim\tgirl\tgirl\n\
             девушкам\tдевушка\tNOUN\tgender=fem|number=plur|case=dat|animacy=anim\tgirl\tgirl\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\twoman\twoman\n\
             женщинами\tженщина\tNOUN\tgender=fem|number=plur|case=ins|animacy=anim\twoman\twoman\n\
             мужчин\tмужчина\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\tman\tman\n\
             коллег\tколлега\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim|Ms-f\tcolleague\tcolleague\n",
        );

        for text in ["двоих мужчин", "двоих коллег"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }

        for (text, expected) in [
            ("двоих девушек", "двух девушек"),
            ("троих женщин", "трёх женщин"),
            ("двоих девушках", "двух девушках"),
            ("двоими девушками", "двумя девушками"),
            ("троими женщинами", "тремя женщинами"),
            ("Двоих девушек", "Двух девушек"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
            assert_eq!(
                issues[0].proof.as_ref().map(|proof| proof.kind()),
                Some(DiagnosticProofKind::QuantityConflict),
                "{text}"
            );
        }

        for text in ["двоим девушкам", "двоих, девушек"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn dative_collective_homonyms_require_unique_preposition_government() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "двоим\tдвое\tNUMR\tcase=dat|Coll\ttwo-coll\ttwo-coll\n\
             двоим\tдвоить\tVERB\tnumber=plur|person=1|tense=pres|verb_form=finite\n\
             троим\tтрое\tNUMR\tcase=dat|Coll\tthree-coll\tthree-coll\n\
             троим\tтроить\tVERB\tnumber=plur|person=1|tense=pres|verb_form=finite\n\
             девушкам\tдевушка\tNOUN\tgender=fem|number=plur|case=dat|animacy=anim\tgirl\tgirl\n\
             девушек\tдевушка\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\tgirl\tgirl\n\
             женщинам\tженщина\tNOUN\tgender=fem|number=plur|case=dat|animacy=anim\twoman\twoman\n\
             мужчинам\tмужчина\tNOUN\tgender=masc|number=plur|case=dat|animacy=anim\tman\tman\n\
             коллегам\tколлега\tNOUN\tgender=fem|number=plur|case=dat|animacy=anim|Ms-f\tcolleague\tcolleague\n\
             саням\tсани\tNOUN\tnumber=plur|case=dat|animacy=inan|Pltm\tsled\tsled\n",
        );

        for (text, expected) in [
            ("к двоим девушкам", "двум девушкам"),
            ("благодаря троим женщинам", "трём женщинам"),
            ("Согласно Двоим девушкам", "Двум девушкам"),
            ("вопреки троим женщинам", "трём женщинам"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
            let proof = issues[0].proof.as_ref().expect("proof");
            assert_eq!(proof.kind(), DiagnosticProofKind::QuantityConflict);
            assert!(proof.facts().iter().any(|fact| fact.key == "preposition"));
            assert!(proof
                .facts()
                .iter()
                .any(|fact| fact.key == "resolved_case" && fact.value == "dative"));
        }

        for text in [
            "двоим девушкам",
            "о двоим девушкам",
            "к двоим мужчинам",
            "к двоим коллегам",
            "к двоим саням",
            "к двоим, девушкам",
            "к двоим девушек",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn collective_range_uses_paucal_and_many_cardinal_targets() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "четверо\tчетверо\tNUMR\tcase=nom|Coll\tfour-coll\tfour-coll\n\
             четверо\tчетверо\tNUMR\tcase=acc|animacy=inan|Coll\tfour-coll\tfour-coll\n\
             пятеро\tпятеро\tNUMR\tcase=nom|Coll\tfive-coll\tfive-coll\n\
             пятеро\tпятеро\tNUMR\tcase=acc|animacy=inan|Coll\tfive-coll\tfive-coll\n\
             шестеро\tшестеро\tNUMR\tcase=nom|Coll\tsix-coll\tsix-coll\n\
             шестеро\tшестеро\tNUMR\tcase=acc|animacy=inan|Coll\tsix-coll\tsix-coll\n\
             семеро\tсемеро\tNUMR\tcase=nom|Coll\tseven-coll\tseven-coll\n\
             семеро\tсемеро\tNUMR\tcase=acc|animacy=inan|Coll\tseven-coll\tseven-coll\n\
             восьмеро\tвосьмеро\tNUMR\tcase=nom|Coll\teight-coll\teight-coll\n\
             восьмеро\tвосьмеро\tNUMR\tcase=acc|animacy=inan|Coll\teight-coll\teight-coll\n\
             девятеро\tдевятеро\tNUMR\tcase=nom|Coll\tnine-coll\tnine-coll\n\
             девятеро\tдевятеро\tNUMR\tcase=acc|animacy=inan|Coll\tnine-coll\tnine-coll\n\
             десятеро\tдесятеро\tNUMR\tcase=nom|Coll\tten-coll\tten-coll\n\
             десятеро\tдесятеро\tNUMR\tcase=acc|animacy=inan|Coll\tten-coll\tten-coll\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\twoman\twoman\n\
             женщины\tженщина\tNOUN\tgender=fem|number=sing|case=gen|animacy=anim\twoman\twoman\n\
             девушек\tдевушка\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\tgirl\tgirl\n\
             девушек\tдевушка\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\tgirl\tgirl\n\
             девушки\tдевушка\tNOUN\tgender=fem|number=sing|case=gen|animacy=anim\tgirl\tgirl\n\
             девочек\tдевочка\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\tlittle-girl\tlittle-girl\n\
             девочек\tдевочка\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\tlittle-girl\tlittle-girl\n\
             девочки\tдевочка\tNOUN\tgender=fem|number=sing|case=gen|animacy=anim\tlittle-girl\tlittle-girl\n\
             мужчин\tмужчина\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\tman\tman\n\
             детей\tребёнок\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\tchild\tchild\n\
             суток\tсутки\tNOUN\tnumber=plur|case=gen|animacy=inan|Pltm\tday\tday\n\
             коллег\tколлега\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim|Ms-f\tcolleague\tcolleague\n",
        );

        for text in [
            "четверо мужчин",
            "пятеро детей",
            "шестеро суток",
            "семеро коллег",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }

        for (text, expected) in [
            ("четверо женщин", "четыре женщины"),
            ("пятеро девушек", "пять девушек"),
            ("шестеро девочек", "шесть девочек"),
            ("семеро женщин", "семь женщин"),
            ("восьмеро девушек", "восемь девушек"),
            ("девятеро женщин", "девять женщин"),
            ("десятеро девушек", "десять девушек"),
            ("Четверо женщин", "Четыре женщины"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
            assert_eq!(
                issues[0].proof.as_ref().map(|proof| proof.kind()),
                Some(DiagnosticProofKind::QuantityConflict),
                "{text}"
            );
        }

        let punctuation = AnalysisContext::new("четверо, женщин", &morph);
        assert!(run_detector(&rule, &ctx(&punctuation)).unwrap().is_empty());
    }
