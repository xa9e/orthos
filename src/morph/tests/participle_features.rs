    #[test]
    fn opencorpora_participle_tags_project_full_and_short_adjective_form() {
        let full = MorphFeatures::parse("PRTF|pssv|past|femn|sing|nomn");
        assert_eq!(full.adjective_form, Some(AdjectiveForm::Full));
        assert_eq!(full.verb_form, Some(VerbForm::Participle));

        let short = MorphFeatures::parse("PRTS|pssv|past|neut|sing");
        assert_eq!(short.adjective_form, Some(AdjectiveForm::Short));
        assert_eq!(short.verb_form, Some(VerbForm::Participle));
    }

    #[test]
    fn short_participle_is_predicative_but_not_a_full_nominal_modifier() {
        let lexicon = MorphLexicon::parse_tsv(
            "ожидаемо\tожидать\tPRTS\tPRTS|impf|neut|pres|pssv|sing\n\
             ожидаемое\tожидать\tPRTF\tPRTF|impf|neut|nomn|pres|pssv|sing\n",
        );
        let short = first(&lexicon, "ожидаемо");
        let full = first(&lexicon, "ожидаемое");
        assert_eq!(short.features.adjective_form, Some(AdjectiveForm::Short));
        assert!(short.supports_subject_predicate_agreement());
        assert_eq!(full.features.adjective_form, Some(AdjectiveForm::Full));
        assert!(!full.supports_subject_predicate_agreement());
    }
