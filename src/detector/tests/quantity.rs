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

    #[test]
    fn numeral_government_expanded_covers_surface_fallback_modifiers_and_21_25_endings() {
        let r = rule(Detector::NumeralGovernmentExpanded { message: "x".into() });
        // No numeral analyses on purpose: this exercises the narrow citation-form fallback that
        // complements morphology-backed GovernmentFrames without duplicating them.
        let morph = MorphLexicon::parse_tsv(
            "новых\tновый\tADJ\tnumber=plur|case=gen\n\
             новый\tновый\tADJ\tgender=masc|number=sing|case=nom\n\
             фоновых\tфоновый\tADJ\tnumber=plur|case=gen\n\
             активных\tактивный\tADJ\tnumber=plur|case=gen\n\
             дом\tдом\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             дома\tдом\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
             домов\tдом\tNOUN\tgender=masc|number=plur|case=gen|animacy=inan\n\
             запрос\tзапрос\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             запроса\tзапрос\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
             запросов\tзапрос\tNOUN\tgender=masc|number=plur|case=gen|animacy=inan\n",
        );

        for text in [
            "два новых дом",
            "три новых дом",
            "четыре новых дом",
            "пять новых дома",
            "десять фоновых дома",
            "одиннадцать новых дома",
            "девятнадцать активных дома",
            "двадцать новых дома",
            "двадцать один новый запросов",
            "двадцать два новых запрос",
            "двадцать три новых запрос",
            "двадцать четыре новых запрос",
            "двадцать пять новых запроса",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:#?}");
            assert!(issues[0].replacement.is_none(), "expanded fixes are intentionally diagnostic-only: {text}");
            assert_eq!(
                issues[0].proof.as_ref().map(|proof| proof.kind()),
                Some(DiagnosticProofKind::QuantityConflict),
                "{text}"
            );
        }
    }

    #[test]
    fn numeral_government_expanded_handles_genitive_quantity_markers_without_compound_internals() {
        let r = rule(Detector::NumeralGovernmentExpanded { message: "x".into() });
        // Keep the numerals out of this tiny lexicon so existing numeral GovernmentFrames do not
        // own the same conflict; the expanded detector is specifically testing its surface fallback.
        let morph = MorphLexicon::parse_tsv(
            "повторных\tповторный\tADJ\tnumber=plur|case=gen\n\
             последних\tпоследний\tADJ\tnumber=plur|case=gen\n\
             попыток\tпопытка\tNOUN\tgender=fem|number=plur|case=gen|animacy=inan\n\
             версия\tверсия\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             версий\tверсия\tNOUN\tgender=fem|number=plur|case=gen|animacy=inan\n\
             запросов\tзапрос\tNOUN\tgender=masc|number=plur|case=gen|animacy=inan\n",
        );

        for text in [
            "не более три повторных попыток",
            "порядка десять запросов",
            "до пяти последних версия",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:#?}");
            assert!(issues[0].replacement.is_none(), "{text}");
        }

        for text in [
            "не более трёх повторных попыток",
            "до пяти последних версий",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn numeral_government_expanded_uses_modifier_evidence_when_technical_head_is_unknown() {
        let r = rule(Detector::NumeralGovernmentExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "быстрого\tбыстрый\tADJ\tgender=masc|number=sing|case=gen\n\
             новая\tновый\tADJ\tgender=fem|number=sing|case=nom\n\
             новых\tновый\tADJ\tnumber=plur|case=gen\n\
             файл\tфайл\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );

        for text in [
            "два нового сервера",
            "пять быстрого задания",
            "шесть новая задача",
            "восемь тестовых файл",
            "десять резервного файл",
            "до семи новая задача",
            "двадцать пять нового сервера",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:#?}");
            assert!(issues[0].replacement.is_none(), "{text}");
        }

        for text in [
            "два новые версии",
            "двадцать две новых версии",
            "пять новых миллисекунд",
            "пять новая миллисекунда",
            "пять нового API",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn numeral_government_expanded_does_not_duplicate_existing_quantity_conflicts() {
        let r = rule(Detector::NumeralGovernmentExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "два\tдва\tNUMR\tnum_class=paucal|case=nom\n\
             новых\tновый\tADJ\tnumber=plur|case=gen\n\
             дом\tдом\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("два новых дом", &morph);
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn numeral_government_expanded_stays_quiet_on_technical_numeric_boundaries_and_measurements() {
        let r = rule(Detector::NumeralGovernmentExpanded { message: "x".into() });
        // Numeral analyses are deliberately absent here too: safety must hold even when the
        // expanded detector is operating purely from its conservative surface vocabulary.
        let morph = MorphLexicon::parse_tsv(
            "новых\tновый\tADJ\tnumber=plur|case=gen\n\
             целых\tцелый\tADJ\tnumber=plur|case=gen\n\
             дом\tдом\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             дома\tдом\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
             миллисекунда\tмиллисекунда\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             процента\tпроцент\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n",
        );

        for text in [
            "2.4.1 версии",
            "127.0.0.1 адрес",
            "2–3 дома",
            "два-три дом",
            "два – три дом",
            "2,5 миллисекунда",
            "два целых процента",
            "пять миллисекунда",
            "сто двадцать два новых дом",
            "`пять новых дом`",
            "идентификатор v2 пять",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn expanded_compound_numeral_covers_direct_two_and_three_component_heads() {
        let r = rule(Detector::CompoundNumeralNominalAgreementExpanded {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "два\tдва\tNUMR\tnum_class=paucal|gender=masc|case=nom\n\
                 три\tтри\tNUMR\tnum_class=paucal|case=nom\n\
                 один\tодин\tNUMR\tnum_class=one|gender=masc|number=sing|case=nom\n\
                 файл\tфайл\tNOUN\tgender=masc|number=sing|case=nom\n\
                 файла\tфайл\tNOUN\tgender=masc|number=sing|case=gen\n\
                 файлов\tфайл\tNOUN\tgender=masc|number=plur|case=gen\n\
                 запрос\tзапрос\tNOUN\tgender=masc|number=sing|case=nom\n\
                 запроса\tзапрос\tNOUN\tgender=masc|number=sing|case=gen\n\
                 запросов\tзапрос\tNOUN\tgender=masc|number=plur|case=gen\n\
                 объект\tобъект\tNOUN\tgender=masc|number=sing|case=nom\n\
                 объектов\tобъект\tNOUN\tgender=masc|number=plur|case=gen\n",
        );

        for text in ["сто три запросов", "двести пятьдесят один объектов"]
        {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
            assert_eq!(issues[0].replacement, None, "{text}");
            assert_eq!(
                issues[0].proof.as_ref().map(|proof| proof.kind()),
                Some(DiagnosticProofKind::QuantityConflict),
                "{text}"
            );
        }

        for text in [
            "двадцать два файла",
            "сто три запроса",
            "двести пятьдесят один объект",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert!(issues.is_empty(), "{text}: {issues:?}");
        }
    }

    #[test]
    fn expanded_compound_numeral_handles_modifiers_without_claiming_simple_numerals() {
        let r = rule(Detector::CompoundNumeralNominalAgreementExpanded {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "три\tтри\tNUMR\tnum_class=paucal|case=nom\n\
                 два\tдва\tNUMR\tnum_class=paucal|gender=masc|case=nom\n\
                 новых\tновый\tADJ\tnumber=plur|case=gen\n\
                 важных\tважный\tADJ\tnumber=plur|case=gen\n\
                 запроса\tзапрос\tNOUN\tgender=masc|number=sing|case=gen\n\
                 запросов\tзапрос\tNOUN\tgender=masc|number=plur|case=gen\n\
                 файлов\tфайл\tNOUN\tgender=masc|number=plur|case=gen\n",
        );

        let bad = AnalysisContext::new("Все сто три новых важных запросов готовы", &morph);
        assert_eq!(run_detector(&r, &ctx(&bad)).unwrap().len(), 1);

        let good = AnalysisContext::new("Все сто три новых важных запроса готовы", &morph);
        assert!(run_detector(&r, &ctx(&good)).unwrap().is_empty());

        for a13_owned in ["два файлов", "двадцать два файлов"] {
            let analysis = AnalysisContext::new(a13_owned, &morph);
            assert!(
                run_detector(&r, &ctx(&analysis)).unwrap().is_empty(),
                "{a13_owned}"
            );
        }
    }

    #[test]
    fn expanded_compound_numeral_oblique_requires_pure_common_case() {
        let r = rule(Detector::CompoundNumeralNominalAgreementExpanded {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "двухсот\tдвести\tNUMR\tcase=gen\n\
                 тридцати\tтридцать\tNUMR\tcase=gen\n\
                 тридцать\tтридцать\tNUMR\tcase=nom\n\
                 запрос\tзапрос\tNOUN\tgender=masc|number=sing|case=nom\n\
                 запросов\tзапрос\tNOUN\tgender=masc|number=plur|case=gen\n\
                 двумстам\tдвести\tNUMR\tcase=dat\n\
                 пятидесяти\tпятьдесят\tNUMR\tcase=dat\n\
                 одному\tодин\tNUMR\tnum_class=one|gender=masc|number=sing|case=dat\n\
                 объекту\tобъект\tNOUN\tgender=masc|number=sing|case=dat\n\
                 объектов\tобъект\tNOUN\tgender=masc|number=plur|case=gen\n",
        );

        let typed_two = rule(Detector::CompoundNumeralNominalGroupAgreementBasic {
            message: "x".into(),
        });
        let typed_three = rule(Detector::TypedCompoundNumeralNominalGroupAgreementBasic {
            message: "x".into(),
        });
        // The complete cardinal class model now owns the oblique head
        // conflicts. The expanded fallback must still detect the mixed
        // component-case error below, but must not duplicate these fixes.
        for (bad, good, owner) in [
            ("двухсот тридцати запрос", "двухсот тридцати запросов", &typed_two),
            ("двумстам пятидесяти одному объектов", "двумстам пятидесяти одному объекту", &typed_three),
        ] {
            let wrong = AnalysisContext::new(bad, &morph);
            let typed = run_detector(owner, &ctx(&wrong)).unwrap();
            assert_eq!(typed.len(), 1, "{bad}: {typed:?}");
            assert_eq!(typed[0].replacement.as_deref(), Some(good), "{bad}");
            assert!(run_detector(&r, &ctx(&wrong)).unwrap().is_empty(), "{bad}");
            let correct = AnalysisContext::new(good, &morph);
            assert!(run_detector(owner, &ctx(&correct)).unwrap().is_empty(), "{good}");
            assert!(run_detector(&r, &ctx(&correct)).unwrap().is_empty(), "{good}");
        }

        let mixed_case = AnalysisContext::new("двухсот тридцать запросов", &morph);
        assert_eq!(run_detector(&r, &ctx(&mixed_case)).unwrap().len(), 1);

        let ambiguous = MorphLexicon::parse_tsv(
            "двухсот\tдвести\tNUMR\tcase=gen\n\
                 тридцать\tтридцать\tNUMR\tcase=nom\n\
                 тридцать\tтридцать\tNOUN\tgender=fem|number=sing|case=nom\n\
                 запросов\tзапрос\tNOUN\tgender=masc|number=plur|case=gen\n",
        );
        let ambiguous_case = AnalysisContext::new("двухсот тридцать запросов", &ambiguous);
        assert!(run_detector(&r, &ctx(&ambiguous_case)).unwrap().is_empty());
    }

    #[test]
    fn expanded_compound_numeral_uses_unique_preposition_case_as_oblique_anchor() {
        let r = rule(Detector::CompoundNumeralNominalAgreementExpanded {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "тридцать\tтридцать\tNUMR\tcase=nom\n\
                 сорок\tсорок\tNUMR\tcase=nom\n\
                 одному\tодин\tNUMR\tnum_class=one|gender=masc|number=sing|case=dat\n\
                 запросов\tзапрос\tNOUN\tgender=masc|number=plur|case=gen\n",
        );

        for text in [
            "до двухсот тридцать запросов",
            "между двумястами пятьдесят шестью узлами",
            "к двумстам сорок одному событию",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert_eq!(
                run_detector(&r, &ctx(&analysis)).unwrap().len(),
                1,
                "{text}"
            );
        }

        for text in [
            "до двухсот тридцати запросов",
            "между двумястами пятьюдесятью шестью узлами",
            "к двумстам сорока одному событию",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(
                run_detector(&r, &ctx(&analysis)).unwrap().is_empty(),
                "{text}"
            );
        }
    }

    #[test]
    fn expanded_compound_numeral_ignores_numeric_identifiers_and_code_boundaries() {
        let r = rule(Detector::CompoundNumeralNominalAgreementExpanded {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "двадцать\tдвадцать\tNUMR\tnum_class=many|case=nom\n\
                 два\tдва\tNUMR\tnum_class=paucal|gender=masc|case=nom\n\
                 файлов\tфайл\tNOUN\tgender=masc|number=plur|case=gen\n",
        );
        for text in [
            "Версия 2.22.3, адрес 192.168.22.3, дата 22.03.2026.",
            "Константа `двадцать два файлов` оставлена в примере кода.",
            "```text\nдвадцать два файлов\n```",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert!(issues.is_empty(), "{text}: {issues:?}");
        }
    }
