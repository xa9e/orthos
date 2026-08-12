    #[test]
    fn modifier_detector_repairs_full_participle_gender() {
        let r = rule(Detector::NominalGroupModifierAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "прочитанный\tпрочитать\tPRTF\tgender=masc|number=sing|case=nom|tense=past|aspect=perf|voice=pass\n\
             прочитанная\tпрочитать\tPRTF\tgender=fem|number=sing|case=nom|tense=past|aspect=perf|voice=pass\n\
             книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("прочитанный книга", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("прочитанная книга"));
        let proof = issues[0].proof.as_ref().expect("agreement proof");
        assert_eq!(proof.kind(), DiagnosticProofKind::AgreementConflict);
        let conflict = proof.conflict().expect("modifier-head conflict");
        assert_eq!(conflict.expected, vec!["Feminine"]);
        assert_eq!(conflict.observed, vec!["Masculine"]);
    }

    #[test]
    fn modifier_detector_does_not_treat_short_participle_as_attribute() {
        let r = rule(Detector::NominalGroupModifierAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "прочитан\tпрочитать\tPRTS\tgender=masc|number=sing|tense=past|aspect=perf|voice=pass|adj_form=short\n\
             книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("прочитан книга", &morph);

        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn modifier_detector_preserves_participle_voice_in_replacement() {
        let r = rule(Detector::NominalGroupModifierAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "прочитанный\tпрочитать\tPRTF\tgender=masc|number=sing|case=nom|tense=past|aspect=perf|voice=pass\n\
             прочитанная\tпрочитать\tPRTF\tgender=fem|number=sing|case=nom|tense=past|aspect=perf|voice=pass\n\
             прочитавшая\tпрочитать\tPRTF\tgender=fem|number=sing|case=nom|tense=past|aspect=perf|voice=act\n\
             книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("прочитанный книга", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("прочитанная книга"));
    }
