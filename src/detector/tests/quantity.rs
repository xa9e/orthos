    #[test]
    fn typed_compound_numeral_accepts_known_components_with_noun_homonyms() {
        let r = rule(Detector::TypedCompoundNumeralNominalGroupAgreementBasic {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "сто\tсто\tNUMR\tcase=nom\n\
             сто\tсто\tNOUN\tgender=fem|number=sing|case=nom\n\
             двадцать\tдвадцать\tNUMR\tcase=nom\n\
             два\tдва\tNUMR\tcase=nom|gender=masc\n\
             пять\tпять\tNUMR\tcase=nom\n\
             новых\tновый\tADJ\tnumber=plur|case=gen\n\
             новых\tновое\tNOUN\tnumber=plur|case=gen\n\
             дом\tдом\tNOUN\tgender=masc|number=sing|case=nom\n\
             дома\tдом\tNOUN\tgender=masc|number=sing|case=gen\n\
             дома\tдом\tNOUN\tgender=masc|number=plur|case=nom\n",
        );

        for text in [
            "Сто двадцать два новых дом",
            "Сто двадцать пять дома",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(
                issues[0].proof.as_ref().map(|proof| proof.kind()),
                Some(DiagnosticProofKind::QuantityConflict),
                "{text}"
            );
        }
    }

    #[test]
    fn numeral_noun_detector_suggests_case_and_number_replacement() {
        let r = rule(Detector::NumeralNounAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::demo();

        let paucal = AnalysisContext::new("два дом", &morph);
        let paucal_issues = run_detector(&r, &ctx(&paucal)).unwrap();
        assert_eq!(paucal_issues.len(), 1);
        assert_eq!(paucal_issues[0].replacement.as_deref(), Some("два дома"));

        let many = AnalysisContext::new("пять дом", &morph);
        let many_issues = run_detector(&r, &ctx(&many)).unwrap();
        assert_eq!(many_issues.len(), 1);
        assert_eq!(many_issues[0].replacement.as_deref(), Some("пять домов"));
    }

    #[test]
    fn numeral_noun_detector_repairs_oblique_cardinal_case_and_number() {
        let r = rule(Detector::NumeralNounAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "двум\tдва\tNUMR\tnum_class=paucal|case=dat\n\
             дому\tдом\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n\
             домам\tдом\tNOUN\tgender=masc|number=plur|case=dat|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("двум дому", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("двум домам"));
        let proof = issues[0].proof.as_ref().expect("quantity proof");
        let conflict = proof.conflict().expect("quantity conflict");
        assert_eq!(
            conflict.expected,
            vec!["case=Dative", "number=Plural"]
        );
        assert_eq!(
            conflict.observed,
            vec!["case=Dative", "number=Singular"]
        );
    }

    #[test]
    fn adjacent_quantity_rule_ignores_ambiguous_modifier_before_noun() {
        let r = rule(Detector::NumeralNounAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "два\tдва\tNUMR\tcase=nom\n\
             новых\tновый\tADJ\tnumber=plur|case=gen\n\
             новых\tновое\tNOUN\tnumber=plur|case=gen\n\
             дом\tдом\tNOUN\tgender=masc|number=sing|case=nom\n\
             дома\tдом\tNOUN\tgender=masc|number=sing|case=gen\n",
        );
        let analysis = AnalysisContext::new("два новых дом", &morph);

        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert!(issues.is_empty());
    }
