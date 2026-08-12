    #[test]
    fn subject_predicate_detector_repairs_binary_additive_coordination_number() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "маша\tмаша\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             петя\tпетя\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             и\tи\tCONJ\tindecl\n\
             пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind|verb_form=finite|aspect=perf\n\
             пришли\tприйти\tVERB\tnumber=plur|tense=past|mood=ind|verb_form=finite|aspect=perf\n",
        );
        let analysis = AnalysisContext::new("маша и петя пришёл", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("маша и петя пришли"));
        let conflict = issues[0]
            .proof
            .as_ref()
            .and_then(|proof| proof.conflict())
            .expect("coordination number conflict");
        assert_eq!(conflict.expected, vec!["Plural"]);
        assert_eq!(conflict.observed, vec!["Singular"]);
    }

    #[test]
    fn subject_predicate_detector_does_not_force_plural_for_disjunction() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "маша\tмаша\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             петя\tпетя\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             или\tили\tCONJ\tindecl\n\
             пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind|verb_form=finite|aspect=perf\n",
        );
        let analysis = AnalysisContext::new("маша или петя пришёл", &morph);
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn subject_predicate_detector_does_not_guess_person_for_pronoun_coordination() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "я\tя\tNPRO\tnumber=sing|person=1|case=nom\n\
             ты\tты\tNPRO\tnumber=sing|person=2|case=nom\n\
             и\tи\tCONJ\tindecl\n\
             идёт\tидти\tVERB\tnumber=sing|person=3|tense=pres|mood=ind|verb_form=finite|aspect=impf\n",
        );
        let analysis = AnalysisContext::new("я и ты идёт", &morph);
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }
