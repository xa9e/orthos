    #[test]
    fn relative_case_reviewed_dative_frame_is_owned_by_basic() {
        let basic = rule(Detector::RelativePronounCaseRoleBasic { message: "x".into() });
        let expanded = rule(Detector::RelativePronounCaseRoleExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen\n\
             которому\tкоторый\tADJF\tgender=masc|number=sing|case=dat\n\
             подключается\tподключаться\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             клиент\tклиент\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        );
        let analysis = AnalysisContext::new("Сервис, к которого подключается клиент", &morph);
        let issues = run_detector(&basic, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("которому"));
        let proof = issues[0].proof.as_ref().unwrap();
        assert_eq!(proof.kind(), DiagnosticProofKind::GovernmentConflict);
        assert!(proof.facts().iter().any(|fact| {
            fact.key == "relative_expected_case" && fact.value == "Dative"
        }));
        assert!(run_detector(&expanded, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn relative_case_expanded_repairs_unique_genitive_preposition() {
        let r = rule(Detector::RelativePronounCaseRoleExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "архив\tархив\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             которому\tкоторый\tADJF\tgender=masc|number=sing|case=dat\n\
             которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen\n\
             загружается\tзагружаться\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             конфигурация\tконфигурация\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Архив, из которому загружается конфигурация", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("которого"));
    }

    #[test]
    fn relative_case_reviewed_instrumental_frame_is_owned_by_basic() {
        let basic = rule(Detector::RelativePronounCaseRoleBasic { message: "x".into() });
        let expanded = rule(Detector::RelativePronounCaseRoleExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "проект\tпроект\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen\n\
             которым\tкоторый\tADJF\tgender=masc|number=sing|case=ins\n\
             работает\tработать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             команда\tкоманда\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Проект, над которого работает команда", &morph);
        let issues = run_detector(&basic, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("которым"));
        assert!(run_detector(&expanded, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn relative_case_expanded_abstains_on_ambiguous_preposition_without_verb_frame() {
        let r = rule(Detector::RelativePronounCaseRoleExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "протокол\tпротокол\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen\n\
             котором\tкоторый\tADJF\tgender=masc|number=sing|case=prep\n\
             спорит\tспорить\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             команда\tкоманда\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Протокол, о которого спорит команда", &morph);
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn relative_case_expanded_does_not_duplicate_basic_reviewed_verb_frame() {
        let expanded = rule(Detector::RelativePronounCaseRoleExpanded { message: "x".into() });
        let basic = rule(Detector::RelativePronounCaseRoleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "протокол\tпротокол\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen\n\
             котором\tкоторый\tADJF\tgender=masc|number=sing|case=prep\n\
             говорит\tговорить\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             документация\tдокументация\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Протокол, о которого говорит документация", &morph);
        assert_eq!(run_detector(&basic, &ctx(&analysis)).unwrap().len(), 1);
        assert!(run_detector(&expanded, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn relative_case_expanded_accepts_already_governed_unique_preposition() {
        let r = rule(Detector::RelativePronounCaseRoleExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             которому\tкоторый\tADJF\tgender=masc|number=sing|case=dat\n\
             подключается\tподключаться\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             клиент\tклиент\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        );
        let analysis = AnalysisContext::new("Сервис, к которому подключается клиент", &morph);
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn relative_case_reviewed_frame_keeps_diagnostic_without_nonexistent_unique_fix() {
        let basic = rule(Detector::RelativePronounCaseRoleBasic { message: "x".into() });
        let expanded = rule(Detector::RelativePronounCaseRoleExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen\n\
             подключается\tподключаться\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             клиент\tклиент\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        );
        let analysis = AnalysisContext::new("Сервис, к которого подключается клиент", &morph);
        let issues = run_detector(&basic, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert!(issues[0].replacement.is_none());
        assert!(run_detector(&expanded, &ctx(&analysis)).unwrap().is_empty());
    }
