    #[test]
    fn relative_case_role_repairs_reviewed_bare_dative_object() {
        let r = rule(Detector::RelativePronounCaseRoleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "сотрудник\tсотрудник\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen\n\
             которому\tкоторый\tADJF\tgender=masc|number=sing|case=dat\n\
             помогает\tпомогать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             коллега\tколлега\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        );
        let analysis = AnalysisContext::new("Сотрудник, которого помогает коллега", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("которому"));
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::GovernmentConflict)
        );
    }

    #[test]
    fn relative_case_role_repairs_reviewed_bare_instrumental_object() {
        let r = rule(Detector::RelativePronounCaseRoleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которую\tкоторый\tADJF\tgender=fem|number=sing|case=acc|animacy=inan\n\
             которой\tкоторый\tADJF\tgender=fem|number=sing|case=ins\n\
             управляет\tуправлять\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             оператор\tоператор\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        );
        let analysis = AnalysisContext::new("Система, которую управляет оператор", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("которой"));
    }

    #[test]
    fn personal_common_gender_does_not_authorize_a_declension_based_rewrite() {
        let agreement = rule(Detector::RelativePronounAntecedentAgreementBasic { message: "x".into() });
        let role = rule(Detector::RelativePronounCaseRoleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "коллега\tколлега\tNOUN\tMs-f|anim|femn|sing|nomn\n\
             моя\tмой\tADJF\tfemn|sing|nomn\n\
             мой\tмой\tADJF\tmasc|sing|nomn\n\
             мой\tмой\tADJF\tmasc|sing|accs\n\
             позвонил\tпозвонить\tVERB\tmasc|sing|past|indc|intr\n\
             позвонила\tпозвонить\tVERB\tfemn|sing|past|indc|intr\n\
             сестра\tсестра\tNOUN\tanim|femn|sing|nomn\n\
             которому\tкоторый\tADJF\tmasc|sing|datv\n\
             которой\tкоторый\tADJF\tfemn|sing|datv\n\
             которого\tкоторый\tADJF\tmasc|sing|gent\n\
             которое\tкоторый\tADJF\tneut|sing|nomn\n\
             которая\tкоторый\tADJF\tfemn|sing|nomn\n\
             помогает\tпомогать\tVERB\tVERB|intr|sing|3per|pres|ind\n\
             друг\tдруг\tNOUN\tmasc|sing|nomn|anim\n",
        );
        for text in [
            "Коллега, которому помогает друг, позвонил",
            "Мой коллега, которому помогает друг, позвонил",
            "Коллега, которой помогает друг",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&agreement, &ctx(&analysis)).unwrap().is_empty());
        }
        for (detector, text) in [
            (&agreement, "Коллега, которое помогает другу, позвонил"),
            (&agreement, "Коллега, которому помогает друг, позвонила"),
            (&agreement, "Моя коллега, которому помогает друг, позвонила"),
            (&agreement, "Моя коллега, которому помогает друг, позвонил"),
            (&role, "Коллега, которого помогает друг"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(detector, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
            assert!(issues[0].replacement.is_none(), "{text}: {issues:?}");
        }
        let analysis = AnalysisContext::new("Сестра, которому помогает друг", &morph);
        let issues = run_detector(&agreement, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Сестра, которой"));
    }
