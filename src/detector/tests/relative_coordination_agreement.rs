    #[test]
    fn plural_relative_pronoun_can_agree_with_coordinated_antecedent() {
        let r = rule(Detector::RelativePronounAntecedentAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "проект\tпроект\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             и\tи\tCONJ\tindecl\n\
             система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которые\tкоторый\tADJF\tnumber=plur|case=nom|adj_form=full\n\
             работают\tработать\tVERB\tVERB|intr|number=plur|person=3|tense=pres|mood=ind\n\
             готовы\tготовый\tADJS\tnumber=plur|adj_form=short\n",
        );
        let analysis = AnalysisContext::new(
            "Проект и система, которые работают, готовы",
            &morph,
        );
        assert!(analysis.fact_store().coordination_groups().iter().any(|group| {
            group.kind == crate::syntax::CoordinationGroupKind::NominalSubject
                && group.agreement_number == Some(crate::morph::Number::Plural)
        }));
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn plural_relative_pronoun_still_conflicts_with_single_singular_antecedent() {
        let r = rule(Detector::RelativePronounAntecedentAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которые\tкоторый\tADJF\tnumber=plur|case=nom|adj_form=full\n\
             работают\tработать\tVERB\tVERB|intr|number=plur|person=3|tense=pres|mood=ind\n",
        );
        let analysis = AnalysisContext::new("Система, которые работают", &morph);
        assert_eq!(run_detector(&r, &ctx(&analysis)).unwrap().len(), 1);
    }
