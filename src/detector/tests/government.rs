    #[test]
    fn detects_basic_preposition_government() {
        let r = rule(Detector::PrepositionGovernmentBasic { message: "x".into() });
        let text = "к дом";
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("к дому"));
    }

    #[test]
    fn preposition_government_suppresses_name_uncertainty_and_fixed_role_forms() {
        let r = rule(Detector::PrepositionGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "магнус\tмагнус\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Name\n\
             финка\tфинка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             тан\tтан\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             выселок\tвыселок\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             моника\tмоника\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim|Name\n\
             прачки\tпрачка\tNOUN\tgender=fem|number=plur|case=nom|animacy=anim\n\
             жёны\tжена\tNOUN\tgender=fem|number=plur|case=nom|animacy=anim\n\
             проект\tпроект\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );

        for text in [
            "для Магнус",
            "для Финка",
            "У Тан",
            "от Выселок",
            "у моника",
            "в прачки",
            "в жёны",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }

        let true_error = AnalysisContext::new("для проект", &morph);
        assert_eq!(run_detector(&r, &ctx(&true_error)).unwrap().len(), 1);
    }

    #[test]
    fn detects_preposition_nominal_group_government_through_fact_store() {
        let r = rule(Detector::PrepositionNominalGroupGovernmentBasic { message: "x".into() });
        let text = "согласно новому приказа";
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::GovernmentConflict)
        );
        assert_eq!(
            issues[0].replacement.as_deref(),
            Some("согласно новому приказу")
        );
        assert!(analysis.summary().fact_store_cached);
    }

    #[test]
    fn government_fix_inflects_the_whole_nominal_group() {
        let r = rule(Detector::PrepositionNominalGroupGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("согласно новый приказа", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].replacement.as_deref(),
            Some("согласно новому приказу")
        );
    }

    #[test]
    fn verb_government_fix_combines_target_case_with_intervening_numeral_number() {
        let r = rule(Detector::VerbGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "говорили\tговорить\tVERB\tnumber=plur|tense=past|verb_form=finite\n\
             о\tо\tPREP\tindecl\n\
             двух\tдва\tNUMR\tcase=acc|animacy=anim|num_class=paucal\n\
             двух\tдва\tNUMR\tcase=gen|num_class=paucal\n\
             двух\tдва\tNUMR\tcase=prep|num_class=paucal\n\
             дому\tдом\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n\
             домах\tдом\tNOUN\tgender=masc|number=plur|case=prep|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("говорили о двух дому", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].replacement.as_deref(),
            Some("говорили о двух домах")
        );
    }

    #[test]
    fn direct_verb_government_accepts_numeral_governed_head_case() {
        let r = rule(Detector::VerbGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "проверяю\tпроверять\tVERB\tnumber=sing|person=1|tense=pres|verb_form=finite\n\
             двадцать\tдвадцать\tNUMR\tcase=nom|num_class=many\n\
             двадцать\tдвадцать\tNUMR\tcase=acc|num_class=many\n\
             двух\tдва\tNUMR\tcase=acc|animacy=anim|num_class=paucal\n\
             двух\tдва\tNUMR\tcase=gen|num_class=paucal\n\
             двух\tдва\tNUMR\tcase=prep|num_class=paucal\n\
             сотрудников\tсотрудник\tNOUN\tgender=masc|number=plur|case=acc|animacy=anim\n\
             сотрудников\tсотрудник\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\n",
        );
        let analysis = AnalysisContext::new("проверяю двадцать двух сотрудников", &morph);

        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn government_replacement_preserves_dictionary_variant_branch() {
        let r = rule(Detector::VerbGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "способствовать\tспособствовать\tVERB\tverb_form=infinitive|aspect=impf\n\
             развитием\tразвитие\tNOUN\tgender=neut|number=sing|case=ins|animacy=inan\n\
             развитию\tразвитие\tNOUN\tgender=neut|number=sing|case=dat|animacy=inan\n\
             развитью\tразвитие\tNOUN\tgender=neut|number=sing|case=dat|animacy=inan|v_be\n\
             развитьем\tразвитие\tNOUN\tgender=neut|number=sing|case=ins|animacy=inan|v_be\n",
        );

        let regular = AnalysisContext::new("способствовать развитием", &morph);
        let regular_issues = run_detector(&r, &ctx(&regular)).unwrap();
        assert_eq!(regular_issues.len(), 1);
        assert_eq!(
            regular_issues[0].replacement.as_deref(),
            Some("способствовать развитию")
        );

        let variant = AnalysisContext::new("способствовать развитьем", &morph);
        let variant_issues = run_detector(&r, &ctx(&variant)).unwrap();
        assert_eq!(variant_issues.len(), 1);
        assert_eq!(
            variant_issues[0].replacement.as_deref(),
            Some("способствовать развитью")
        );
    }

    #[test]
    fn government_fix_refuses_half_fixed_nominal_group() {
        let r = rule(Detector::PrepositionNominalGroupGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "новый\tновый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full|degree=pos\n\
             дом\tдом\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             дому\tдом\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("к новый дом", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement, None);
    }


    #[test]
    fn distributive_po_one_narrows_replacement_to_dative() {
        let rule = rule(Detector::PrepositionNominalGroupGovernmentBasic {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "одной\tодин\tADJF\tgender=fem|number=sing|case=dat|adj_form=full|Anum|Apro\tone\tone\n\
             одной\tодин\tADJF\tgender=fem|number=sing|case=prep|adj_form=full|Anum|Apro\tone\tone\n\
             команды\tкоманда\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\tteam\tteam\n\
             команде\tкоманда\tNOUN\tgender=fem|number=sing|case=dat|animacy=inan\tteam\tteam\n\
             команде\tкоманда\tNOUN\tgender=fem|number=sing|case=prep|animacy=inan\tteam\tteam\n\
             команду\tкоманда\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\tteam\tteam\n",
        );
        let analysis = AnalysisContext::new("по одной команды", &morph);
        let issues = run_detector(&rule, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("по одной команде"));
        assert_eq!(
            issues[0]
                .proof
                .as_ref()
                .and_then(|proof| proof.conflict())
                .map(|conflict| conflict.expected.clone()),
            Some(vec!["Dative".into(), "Accusative".into(), "Prepositional".into()])
        );
    }

    #[test]
    fn ambiguous_po_case_without_distributive_one_has_no_replacement() {
        let rule = rule(Detector::PrepositionGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "пытками\tпытка\tNOUN\tgender=fem|number=plur|case=ins|animacy=inan\ttorture\ttorture\n\
             пыткам\tпытка\tNOUN\tgender=fem|number=plur|case=dat|animacy=inan\ttorture\ttorture\n\
             пытки\tпытка\tNOUN\tgender=fem|number=plur|case=acc|animacy=inan\ttorture\ttorture\n\
             пытках\tпытка\tNOUN\tgender=fem|number=plur|case=prep|animacy=inan\ttorture\ttorture\n",
        );
        let analysis = AnalysisContext::new("по пытками", &morph);
        let issues = run_detector(&rule, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement, None);
    }

    #[test]
    fn adjective_noun_detector_prefers_lowercase_common_noun_over_surname_homonym() {
        let r = rule(Detector::AdjNounAgreementDemo { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "красивый\tкрасивый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\tlemma:beautiful\tparadigm:beautiful\n\
             красивая\tкрасивый\tADJ\tgender=fem|number=sing|case=nom|adj_form=full\tlemma:beautiful\tparadigm:beautiful\n\
             машина\tмашин\tNOUN\tgender=masc|number=sing|case=acc|Surn\tlemma:surname\tparadigm:surname\n\
             машина\tмашина\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\tlemma:car\tparadigm:car\n",
        );
        let analysis = AnalysisContext::new("красивый машина", &morph);

        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("красивая машина"));
    }
