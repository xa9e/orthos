    #[test]
    fn bounded_numeral_ranges_expose_endpoint_and_group_spans() {
        let text = "два-три новых дома";
        let tokens = tokenize(text);
        let candidates = bounded_numeral_range_nominal_group_candidates(&tokens, 2);
        let candidate = candidates
            .iter()
            .find(|candidate| candidate.group.head.token.text == "дома")
            .expect("bounded range candidate");

        assert_eq!(candidate.range_token.text, "два-три");
        assert_eq!(candidate.lower.token.text, "два");
        assert_eq!(candidate.upper.token.text, "три");
        assert_eq!(&text[candidate.lower.span.start..candidate.lower.span.end], "два");
        assert_eq!(&text[candidate.upper.span.start..candidate.upper.span.end], "три");
        assert_eq!(&text[candidate.span.start..candidate.span.end], text);
        assert_eq!(candidate.group.modifiers.len(), 1);
        assert!(candidate.is_actionable());

        let en_dash = tokenize("два–три дома");
        let en_dash_candidates = bounded_numeral_range_nominal_group_candidates(&en_dash, 0);
        assert_eq!(en_dash_candidates.len(), 1);
        assert_eq!(en_dash_candidates[0].upper.token.text, "три");

        let digits = tokenize("2–3 дома");
        assert!(bounded_numeral_range_nominal_group_candidates(&digits, 0).is_empty());
    }

    #[test]
    fn bounded_numeral_range_relations_are_morphology_backed_and_conservative() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "два\tдва\tNUMR\tcase=nom\n\
             три\tтри\tNUMR\tcase=nom\n\
             пять\tпять\tNUMR\tcase=nom\n\
             шесть\tшесть\tNUMR\tcase=nom\n\
             двум\tдва\tNUMR\tcase=dat\n\
             трём\tтри\tNUMR\tcase=dat\n\
             двадцать\tдвадцать\tNUMR\tcase=nom|num_class=many\n\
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
            let document = MorphosyntaxDocument::new(text, &lexicon);
            let frames = government_frames_from_morphosyntax(&document);
            assert!(frames.iter().any(|frame| {
                frame.kind == GovernmentFrameKind::Numeral
                    && frame.span == Span::new(0, text.len())
                    && !frame.is_conflict()
            }), "{text}: {frames:#?}");
        }

        for text in ["два-три дом", "пять-шесть дома", "двум-трём дома"] {
            let document = MorphosyntaxDocument::new(text, &lexicon);
            let frames = government_frames_from_morphosyntax(&document);
            let frame = frames
                .iter()
                .find(|frame| frame.kind == GovernmentFrameKind::Numeral)
                .expect("range government frame");
            assert!(frame.is_conflict(), "{text}: {frame:#?}");
            assert_eq!(frame.span, Span::new(0, text.len()));
            assert!(matches!(frame.governor.token.text, "три" | "шесть" | "трём"));
        }

        let ambiguous = crate::morph::MorphLexicon::parse_tsv(
            "два\tдва\tNUMR\tcase=nom\n\
             три\tтри\tNUMR\tcase=nom\n\
             три\tтри\tNOUN\tgender=neut|number=sing|case=nom\n\
             дом\tдом\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let ambiguous_document = MorphosyntaxDocument::new("два-три дом", &ambiguous);
        assert!(
            government_frames_from_morphosyntax(&ambiguous_document)
                .iter()
                .all(|frame| frame.kind != GovernmentFrameKind::Numeral),
            "ambiguous endpoint must not become a confident quantity error"
        );

        let case_mismatch = MorphosyntaxDocument::new("двум-три дом", &lexicon);
        assert!(
            government_frames_from_morphosyntax(&case_mismatch)
                .iter()
                .all(|frame| frame.kind != GovernmentFrameKind::Numeral),
            "range endpoints with no shared case must stay unresolved"
        );

        let partial = MorphosyntaxDocument::new("двадцать два-три дом", &lexicon);
        assert!(
            government_frames_from_morphosyntax(&partial)
                .iter()
                .all(|frame| frame.kind != GovernmentFrameKind::Numeral),
            "a range with a preceding numeral component must stay unresolved"
        );
    }
