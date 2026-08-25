    #[test]
    fn postpositive_participle_opening_comma_requires_bounded_expanded_phrase() {
        let r = rule(Detector::MissingCommaBeforePostpositiveParticipleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             прочитанная\tпрочитать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             вчера\tвчера\tADVB\tindecl\n\
             лежит\tлежать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );
        let missing = AnalysisContext::new("Книга прочитанная вчера, лежит", &morph);
        let issues = run_detector(&r, &ctx(&missing)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some(", "));
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::PunctuationConflict)
        );

        for clean in [
            "Книга, прочитанная вчера, лежит",
            "Книга прочитанная, лежит",
            "Книга прочитанная вчера лежит",
            "Книга прочитанная лежит, рядом",
        ] {
            let analysis = AnalysisContext::new(clean, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{clean}");
        }
    }

    #[test]
    fn postpositive_participle_closing_comma_requires_compatible_main_predicate() {
        let r = rule(Detector::MissingCommaAfterPostpositiveParticipleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             прочитанная\tпрочитать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             вчера\tвчера\tADVB\tindecl\n\
             лежит\tлежать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             готовы\tготовый\tADJS\tADJS|number=plur\n",
        );
        let missing = AnalysisContext::new("Книга, прочитанная вчера лежит", &morph);
        let issues = run_detector(&r, &ctx(&missing)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some(", "));
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::PunctuationConflict)
        );

        for clean in [
            "Книга, прочитанная вчера, лежит",
            "Книга, прочитанная лежит",
            "Книга, прочитанная вчера готовы",
        ] {
            let analysis = AnalysisContext::new(clean, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{clean}");
        }
    }
    #[test]
    fn postpositive_participle_closing_comma_can_use_explicit_main_subject_pair() {
        let r = rule(Detector::MissingCommaAfterPostpositiveParticipleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "книгу\tкнига\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             прочитанную\tпрочитать\tPRTF\tPRTF|gender=fem|number=sing|case=acc|adj_form=full|tense=past|voice=pass\n\
             вчера\tвчера\tADVB\tindecl\n\
             я\tя\tNPRO\tgender=masc|number=sing|case=nom|person=1\n\
             вернул\tвернуть\tVERB\tVERB|tran|gender=masc|number=sing|tense=past|mood=ind\n\
             студенты\tстудент\tNOUN\tnumber=plur|case=nom|animacy=anim\n",
        );
        let missing = AnalysisContext::new("Книгу, прочитанную вчера я вернул", &morph);
        let issues = run_detector(&r, &ctx(&missing)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some(", "));
        assert_eq!(&missing.text()[issues[0].span.start..issues[0].span.end], " ");

        for clean in [
            "Книгу, прочитанную вчера, я вернул",
            "Книгу, прочитанную я вернул",
            "Книгу, прочитанную вчера студенты вернул",
        ] {
            let analysis = AnalysisContext::new(clean, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{clean}");
        }
    }

