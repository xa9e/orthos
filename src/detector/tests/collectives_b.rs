    #[test]
    fn safe_oblique_collective_range_avoids_erykh_case_guessing() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "четверых\tчетверо\tNUMR\tcase=gen|Coll\tfour\tfour\n\
             четверых\tчетверо\tNUMR\tcase=acc|animacy=anim|Coll\tfour\tfour\n\
             четверых\tчетверо\tNUMR\tcase=prep|Coll\tfour\tfour\n\
             четверым\tчетверо\tNUMR\tcase=dat|Coll\tfour\tfour\n\
             четверыми\tчетверо\tNUMR\tcase=ins|Coll\tfour\tfour\n\
             пятерых\tпятеро\tNUMR\tcase=gen|Coll\tfive\tfive\n\
             пятерых\tпятеро\tNUMR\tcase=acc|animacy=anim|Coll\tfive\tfive\n\
             пятерых\tпятеро\tNUMR\tcase=prep|Coll\tfive\tfive\n\
             пятерым\tпятеро\tNUMR\tcase=dat|Coll\tfive\tfive\n\
             пятерыми\tпятеро\tNUMR\tcase=ins|Coll\tfive\tfive\n\
             шестерым\tшестеро\tNUMR\tcase=dat|Coll\tsix\tsix\n\
             шестерыми\tшестеро\tNUMR\tcase=ins|Coll\tsix\tsix\n\
             семерым\tсемеро\tNUMR\tcase=dat|Coll\tseven\tseven\n\
             семерыми\tсемеро\tNUMR\tcase=ins|Coll\tseven\tseven\n\
             восьмерым\tвосьмеро\tNUMR\tcase=dat|Coll\teight\teight\n\
             восьмерыми\tвосьмеро\tNUMR\tcase=ins|Coll\teight\teight\n\
             девятерым\tдевятеро\tNUMR\tcase=dat|Coll\tnine\tnine\n\
             девятерыми\tдевятеро\tNUMR\tcase=ins|Coll\tnine\tnine\n\
             десятерым\tдесятеро\tNUMR\tcase=dat|Coll\tten\tten\n\
             десятерыми\tдесятеро\tNUMR\tcase=ins|Coll\tten\tten\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\twoman\twoman\n\
             женщинах\tженщина\tNOUN\tgender=fem|number=plur|case=prep|animacy=anim\twoman\twoman\n\
             женщинам\tженщина\tNOUN\tgender=fem|number=plur|case=dat|animacy=anim\twoman\twoman\n\
             женщинами\tженщина\tNOUN\tgender=fem|number=plur|case=ins|animacy=anim\twoman\twoman\n\
             мужчинам\tмужчина\tNOUN\tgender=masc|number=plur|case=dat|animacy=anim\tman\tman\n",
        );

        for (text, expected) in [
            ("четверых женщин", "четырёх женщин"),
            ("четверым женщинам", "четырём женщинам"),
            ("четверыми женщинами", "четырьмя женщинами"),
            ("пятерым женщинам", "пяти женщинам"),
            ("пятерыми женщинами", "пятью женщинами"),
            ("шестерым женщинам", "шести женщинам"),
            ("шестерыми женщинами", "шестью женщинами"),
            ("семерым женщинам", "семи женщинам"),
            ("семерыми женщинами", "семью женщинами"),
            ("восьмерым женщинам", "восьми женщинам"),
            ("восьмерыми женщинами", "восемью женщинами"),
            ("девятерым женщинам", "девяти женщинам"),
            ("девятерыми женщинами", "девятью женщинами"),
            ("десятерым женщинам", "десяти женщинам"),
            ("десятерыми женщинами", "десятью женщинами"),
            ("Четверых женщин", "Четырёх женщин"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
        }

        for text in ["пятерых женщин", "четверым мужчинам"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn erykh_collective_requires_preposition_proven_non_accusative_case() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "пятерых\tпятеро\tNUMR\tcase=gen|Coll\tfive\tfive\n\
             пятерых\tпятеро\tNUMR\tcase=acc|animacy=anim|Coll\tfive\tfive\n\
             пятерых\tпятеро\tNUMR\tcase=prep|Coll\tfive\tfive\n\
             шестерых\tшестеро\tNUMR\tcase=gen|Coll\tsix\tsix\n\
             шестерых\tшестеро\tNUMR\tcase=acc|animacy=anim|Coll\tsix\tsix\n\
             шестерых\tшестеро\tNUMR\tcase=prep|Coll\tsix\tsix\n\
             семерых\tсемеро\tNUMR\tcase=gen|Coll\tseven\tseven\n\
             семерых\tсемеро\tNUMR\tcase=acc|animacy=anim|Coll\tseven\tseven\n\
             семерых\tсемеро\tNUMR\tcase=prep|Coll\tseven\tseven\n\
             восьмерых\tвосьмеро\tNUMR\tcase=gen|Coll\teight\teight\n\
             восьмерых\tвосьмеро\tNUMR\tcase=acc|animacy=anim|Coll\teight\teight\n\
             восьмерых\tвосьмеро\tNUMR\tcase=prep|Coll\teight\teight\n\
             девятерых\tдевятеро\tNUMR\tcase=gen|Coll\tnine\tnine\n\
             девятерых\tдевятеро\tNUMR\tcase=acc|animacy=anim|Coll\tnine\tnine\n\
             девятерых\tдевятеро\tNUMR\tcase=prep|Coll\tnine\tnine\n\
             десятерых\tдесятеро\tNUMR\tcase=gen|Coll\tten\tten\n\
             десятерых\tдесятеро\tNUMR\tcase=acc|animacy=anim|Coll\tten\tten\n\
             десятерых\tдесятеро\tNUMR\tcase=prep|Coll\tten\tten\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\twoman\twoman\n\
             женщинах\tженщина\tNOUN\tgender=fem|number=plur|case=prep|animacy=anim\twoman\twoman\n\
             мужчин\tмужчина\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\tman\tman\n",
        );

        for (text, expected) in [
            ("для пятерых женщин", "пяти женщин"),
            ("о шестерых женщинах", "шести женщинах"),
            ("после семерых женщин", "семи женщин"),
            ("при восьмерых женщинах", "восьми женщинах"),
            ("около девятерых женщин", "девяти женщин"),
            ("без десятерых женщин", "десяти женщин"),
            ("Для Пятерых женщин", "Пяти женщин"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
            let proof = issues[0].proof.as_ref().expect("proof");
            assert_eq!(proof.kind(), DiagnosticProofKind::QuantityConflict);
            assert!(proof.facts().iter().any(|fact| fact.key == "preposition"));
        }

        for text in [
            "пятерых женщин",
            "на пятерых женщин",
            "с пятерых женщин",
            "для пятерых мужчин",
            "для пятерых, женщин",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn erykh_collective_uses_proven_accusative_verb_frame() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "проверил\tпроверить\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|aspect=perf|tran\n\
             помог\tпомочь\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|aspect=perf\n\
             ждал\tждать\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|aspect=impf|tran\n\
             пятерых\tпятеро\tNUMR\tcase=gen|Coll\tfive\tfive\n\
             пятерых\tпятеро\tNUMR\tcase=acc|animacy=anim|Coll\tfive\tfive\n\
             пятерых\tпятеро\tNUMR\tcase=prep|Coll\tfive\tfive\n\
             шестерых\tшестеро\tNUMR\tcase=gen|Coll\tsix\tsix\n\
             шестерых\tшестеро\tNUMR\tcase=acc|animacy=anim|Coll\tsix\tsix\n\
             шестерых\tшестеро\tNUMR\tcase=prep|Coll\tsix\tsix\n\
             семерых\tсемеро\tNUMR\tcase=gen|Coll\tseven\tseven\n\
             семерых\tсемеро\tNUMR\tcase=acc|animacy=anim|Coll\tseven\tseven\n\
             семерых\tсемеро\tNUMR\tcase=prep|Coll\tseven\tseven\n\
             восьмерых\tвосьмеро\tNUMR\tcase=gen|Coll\teight\teight\n\
             восьмерых\tвосьмеро\tNUMR\tcase=acc|animacy=anim|Coll\teight\teight\n\
             восьмерых\tвосьмеро\tNUMR\tcase=prep|Coll\teight\teight\n\
             девятерых\tдевятеро\tNUMR\tcase=gen|Coll\tnine\tnine\n\
             девятерых\tдевятеро\tNUMR\tcase=acc|animacy=anim|Coll\tnine\tnine\n\
             девятерых\tдевятеро\tNUMR\tcase=prep|Coll\tnine\tnine\n\
             десятерых\tдесятеро\tNUMR\tcase=gen|Coll\tten\tten\n\
             десятерых\tдесятеро\tNUMR\tcase=acc|animacy=anim|Coll\tten\tten\n\
             десятерых\tдесятеро\tNUMR\tcase=prep|Coll\tten\tten\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\twoman\twoman\n\
             женщинами\tженщина\tNOUN\tgender=fem|number=plur|case=ins|animacy=anim\twoman\twoman\n\
             мужчин\tмужчина\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\tman\tman\n\
             мужчин\tмужчина\tNOUN\tgender=masc|number=plur|case=acc|animacy=anim\tman\tman\n\
             коллег\tколлега\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim|Ms-f\tcolleague\tcolleague\n\
             коллег\tколлега\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim|Ms-f\tcolleague\tcolleague\n",
        );

        for (text, expected) in [
            ("проверил пятерых женщин", "пять женщин"),
            ("проверил шестерых женщин", "шесть женщин"),
            ("проверил семерых женщин", "семь женщин"),
            ("проверил восьмерых женщин", "восемь женщин"),
            ("проверил девятерых женщин", "девять женщин"),
            ("проверил десятерых женщин", "десять женщин"),
            ("Проверил Пятерых женщин", "Пять женщин"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
            let proof = issues[0].proof.as_ref().expect("proof");
            assert_eq!(proof.kind(), DiagnosticProofKind::QuantityConflict);
            assert!(proof.facts().iter().any(|fact| {
                fact.key == "verb_governor" && lower_ru(&fact.value) == "проверил"
            }));
            assert!(proof
                .facts()
                .iter()
                .any(|fact| fact.key == "resolved_case" && fact.value == "accusative"));
        }

        for text in [
            "пятерых женщин",
            "проверил пятерых мужчин",
            "проверил пятерых коллег",
            "помог пятерых женщин",
            "ждал пятерых женщин",
            "проверил пятерых женщинами",
            "проверил пятерых, женщин",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }
