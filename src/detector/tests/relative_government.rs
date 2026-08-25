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
