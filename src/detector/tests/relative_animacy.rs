    #[test]
    fn relative_direct_object_respects_plural_accusative_animacy() {
        let r = rule(Detector::RelativePronounCaseRoleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "сотрудники\tсотрудник\tNOUN\tgender=masc|number=plur|case=nom|animacy=anim\n\
             файлы\tфайл\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n\
             которые\tкоторый\tADJF\tnumber=plur|case=acc|animacy=inan\n\
             которых\tкоторый\tADJF\tnumber=plur|case=acc|animacy=anim\n\
             видит\tвидеть\tVERB\tVERB|tran|number=sing|person=3|tense=pres|mood=ind\n\
             система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );
        for (text, replacement, expected_animacy) in [
            ("Сотрудники, которые видит система", "которых", "Animate"),
            ("Файлы, которых видит система", "которые", "Inanimate"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
            assert_eq!(issues[0].replacement.as_deref(), Some(replacement));
            let conflict = issues[0].proof.as_ref().unwrap().conflict().unwrap();
            assert_eq!(conflict.kind, "relative_pronoun_role_case_animacy");
            assert_eq!(conflict.expected, vec!["Accusative", expected_animacy]);
        }
        for text in [
            "Сотрудники, которых видит система",
            "Файлы, которые видит система",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn relative_direct_object_respects_masculine_singular_accusative_animacy() {
        let r = rule(Detector::RelativePronounCaseRoleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "студент\tстудент\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             документ\tдокумент\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=acc|animacy=inan\n\
             которого\tкоторый\tADJF\tgender=masc|number=sing|case=acc|animacy=anim\n\
             видит\tвидеть\tVERB\tVERB|tran|number=sing|person=3|tense=pres|mood=ind\n\
             система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );
        for (text, replacement) in [
            ("Студент, который видит система", "которого"),
            ("Документ, которого видит система", "который"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
            assert_eq!(issues[0].replacement.as_deref(), Some(replacement));
        }
    }
