    #[test]
    fn modifier_replacement_does_not_create_predicate_disagreement_chain() {
        let r = rule(Detector::NominalGroupModifierAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "новый\tновый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full|degree=pos\tlemma:new\tparadigm:new\n\
             новая\tновый\tADJ\tgender=fem|number=sing|case=nom|adj_form=full|degree=pos\tlemma:new\tparadigm:new\n\
             релиз\tрелиз\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\tlemma:release\tparadigm:release\n\
             должна\tдолжный\tADJ\tgender=fem|number=sing|adj_form=short|degree=pos\tlemma:must\tparadigm:must\n",
        );
        let analysis = AnalysisContext::new("Новая релиз должна", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement, None);
    }

    #[test]
    fn modifier_replacement_uses_observed_case_to_resolve_syncretic_noun() {
        let r = rule(Detector::NominalGroupModifierAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "новый\tновый\tADJF\tgender=masc|number=sing|case=nom|adj_form=full|degree=pos\tlemma:new\tparadigm:new\n\
             новая\tновый\tADJF\tgender=fem|number=sing|case=nom|adj_form=full|degree=pos\tlemma:new\tparadigm:new\n\
             релиз\tрелиз\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\tlemma:release\tparadigm:release\n\
             релиз\tрелиз\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\tlemma:release\tparadigm:release\n",
        );
        let analysis = AnalysisContext::new("Новая релиз", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Новый релиз"));
    }



    #[test]
    fn demonstrative_eto_pronoun_does_not_force_modifier_agreement() {
        let r = rule(Detector::NominalGroupModifierAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::demo();
        for text in ["Это задача", "Это задачи", "Это правила"] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert!(issues.is_empty(), "unexpected modifier issue for {text}: {issues:?}");
        }
    }

    #[test]
    fn inanimate_nom_acc_syncretic_subject_is_allowed_before_third_person_predicate() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("Воркеры работает", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Воркеры работают"));
    }

    #[test]
    fn syncretic_accusative_object_before_first_person_verb_is_not_forced_into_subject_role() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("Воркеры вижу", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert!(issues.is_empty(), "unexpected object-fronting issue: {issues:?}");
    }


    #[test]
    fn syncretic_preverbal_object_yields_to_strong_postposed_subject() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("Дверь закрыл мастер", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert!(issues.is_empty(), "unexpected object-as-subject issue: {issues:?}");
    }


    #[test]
    fn coordinated_inanimate_nom_acc_subject_can_drive_plural_predicate() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("Сервис и сервер работает", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Сервис и сервер работают"));
    }

    #[test]
    fn coordinated_syncretic_object_yields_to_postposed_subject() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("Сервис и сервер проверил инженер", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert!(issues.is_empty(), "unexpected coordinated object issue: {issues:?}");
    }

    #[test]
    fn modifier_replacement_preserves_dictionary_variant_family() {
        let r = rule(Detector::NominalGroupModifierAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "упустили\tупустить\tVERB\tnumber=plur|tense=past|verb_form=finite\n\
             этот\tэтот\tADJF\tApro|Subx|gender=masc|number=sing|case=acc|animacy=inan|adj_form=full\tlemma:this|paradigm:this\n\
             этого\tэтот\tADJF\tApro|Subx|gender=masc|number=sing|case=acc|animacy=anim|adj_form=full\tlemma:this|paradigm:this\n\
             етого\tэтот\tADJF\tApro|Subx|Dist|gender=masc|number=sing|case=acc|animacy=anim|adj_form=full\tlemma:this|paradigm:this\n\
             русского\tрусский\tADJF\tgender=masc|number=sing|case=acc|animacy=anim|adj_form=full\n\
             ветерана\tветеран\tNOUN\tgender=masc|number=sing|case=acc|animacy=anim\n",
        );
        let analysis = AnalysisContext::new("Упустили этот русского ветерана", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "expected typed modifier conflict: {issues:?}");
        assert_eq!(
            issues[0].replacement.as_deref(),
            Some("этого русского ветерана")
        );
    }
