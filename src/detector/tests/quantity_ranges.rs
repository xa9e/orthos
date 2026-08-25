    #[test]
    fn numeral_detector_handles_bounded_word_ranges_without_guessing_ambiguity() {
        let rule = rule(Detector::NumeralNounAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "два\tдва\tNUMR\tcase=nom\n\
             три\tтри\tNUMR\tcase=nom\n\
             пять\tпять\tNUMR\tcase=nom\n\
             шесть\tшесть\tNUMR\tcase=nom\n\
             двум\tдва\tNUMR\tcase=dat\n\
             трём\tтри\tNUMR\tcase=dat\n\
             дом\tдом\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             дома\tдом\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
             домов\tдом\tNOUN\tgender=masc|number=plur|case=gen|animacy=inan\n\
             домам\tдом\tNOUN\tgender=masc|number=plur|case=dat|animacy=inan\n",
        );

        for text in [
            "два-три дома",
            "два–три дома",
            "пять-шесть домов",
            "двум-трём домам",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }

        for (text, expected) in [
            ("два-три дом", "два-три дома"),
            ("два–три дом", "два–три дома"),
            ("пять-шесть дома", "пять-шесть домов"),
            ("двум-трём дома", "двум-трём домам"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:#?}");
            assert_eq!(issues[0].span, Span::new(0, text.len()));
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
            assert_eq!(
                issues[0].proof.as_ref().map(|proof| proof.kind()),
                Some(DiagnosticProofKind::QuantityConflict),
                "{text}"
            );
        }

        let ambiguous = MorphLexicon::parse_tsv(
            "два\tдва\tNUMR\tcase=nom\n\
             три\tтри\tNUMR\tcase=nom\n\
             три\tтри\tNOUN\tgender=neut|number=sing|case=nom\n\
             дом\tдом\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             дома\tдом\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("два-три дом", &ambiguous);
        assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty());

        for text in [
            "2–3 дом",
            "два-три\nдом",
            "когда-нибудь дом",
            "двум-три дом",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }
