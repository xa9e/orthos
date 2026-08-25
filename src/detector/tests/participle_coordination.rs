    fn coordinated_participle_morph() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             прочитанный\tпрочитать\tPRTF\tPRTF|gender=masc|number=sing|case=nom|tense=past|voice=pass\n\
             прочитанная\tпрочитать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|tense=past|voice=pass\n\
             обсуждённая\tобсудить\tPRTF\tPRTF|gender=fem|number=sing|case=nom|tense=past|voice=pass\n\
             и\tи\tCONJ\tindecl\n\
             лежит\tлежать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        )
    }

    #[test]
    fn coordinated_participle_does_not_hide_first_participle_agreement_error() {
        let r = rule(Detector::PostpositiveParticipleAgreementBasic { message: "x".into() });
        let morph = coordinated_participle_morph();
        let analysis = AnalysisContext::new(
            "Книга, прочитанный вчера и обсуждённая сегодня, лежит",
            &morph,
        );
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some("Книга, прочитанная"));
    }

    #[test]
    fn coordinated_participle_phrase_keeps_closing_comma_boundary() {
        let r = rule(Detector::MissingCommaAfterPostpositiveParticipleBasic {
            message: "x".into(),
        });
        let morph = coordinated_participle_morph();
        let missing = AnalysisContext::new(
            "Книга, прочитанная вчера и обсуждённая сегодня лежит",
            &morph,
        );
        let issues = run_detector(&r, &ctx(&missing)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some(", "));

        let complete = AnalysisContext::new(
            "Книга, прочитанная вчера и обсуждённая сегодня, лежит",
            &morph,
        );
        assert!(run_detector(&r, &ctx(&complete)).unwrap().is_empty());
    }

    #[test]
    fn plural_participle_can_agree_with_actionable_coordinated_nominal_head() {
        let r = rule(Detector::PostpositiveParticipleAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "проект\tпроект\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             и\tи\tCONJ\tindecl\n\
             система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             подготовленные\tподготовить\tPRTF\tnumber=plur|case=nom|adj_form=full|tense=past|voice=pass\n\
             командой\tкоманда\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n\
             готовы\tготовый\tADJS\tnumber=plur|adj_form=short\n",
        );
        let analysis = AnalysisContext::new(
            "Проект и система, подготовленные командой, готовы",
            &morph,
        );
        let groups = analysis.fact_store().coordination_groups();
        assert!(groups.iter().any(|group| {
            group.is_actionable()
                && group.agreement_number == Some(crate::morph::Number::Plural)
                && group.members.iter().map(|member| member.token.text).collect::<Vec<_>>()
                    == ["Проект", "система"]
        }), "groups={groups:#?}");
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn plural_participle_over_disjunctive_nominal_group_is_ambiguous_not_nearest_head_error() {
        let r = rule(Detector::PostpositiveParticipleAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "проект\tпроект\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             или\tили\tCONJ\tindecl\n\
             модуль\tмодуль\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             подготовленные\tподготовить\tPRTF\tnumber=plur|case=nom|adj_form=full|tense=past|voice=pass\n\
             командой\tкоманда\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n",
        );
        let analysis = AnalysisContext::new(
            "Проект или модуль, подготовленные командой",
            &morph,
        );
        let group = analysis
            .fact_store()
            .coordination_groups()
            .iter()
            .find(|group| group.kind == crate::syntax::CoordinationGroupKind::NominalSubject)
            .expect("disjunctive nominal group");
        assert_eq!(group.agreement_number, None);
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn coordinated_participle_phrase_keeps_opening_comma_boundary() {
        let r = rule(Detector::MissingCommaBeforePostpositiveParticipleBasic {
            message: "x".into(),
        });
        let morph = coordinated_participle_morph();
        let missing = AnalysisContext::new(
            "Книга прочитанная и обсуждённая сегодня, лежит",
            &morph,
        );
        let issues = run_detector(&r, &ctx(&missing)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some(", "));
    }
