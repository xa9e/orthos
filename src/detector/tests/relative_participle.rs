    #[test]
    fn postpositive_participle_detector_reports_gender_conflict_and_replacement() {
        let r = rule(Detector::PostpositiveParticipleAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             прочитанный\tпрочитать\tPRTF\tPRTF|gender=masc|number=sing|case=nom|tense=past|aspect=perf|voice=pass\n\
             прочитанная\tпрочитать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|tense=past|aspect=perf|voice=pass\n",
        );
        let analysis = AnalysisContext::new("Книга, прочитанный вчера", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Книга, прочитанная"));
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::AgreementConflict)
        );
    }

    #[test]
    fn postpositive_participle_detector_suppresses_competing_right_head() {
        let r = rule(Detector::PostpositiveParticipleAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             прочитанный\tпрочитать\tPRTF\tPRTF|gender=masc|number=sing|case=nom|tense=past|aspect=perf|voice=pass\n\
             автор\tавтор\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        );
        let analysis = AnalysisContext::new("Книга, прочитанный автор", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert!(issues.is_empty());
    }

    #[test]
    fn relative_pronoun_detector_checks_number_and_gender_but_not_case() {
        let r = rule(Detector::RelativePronounAntecedentAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которой\tкоторый\tADJF\tgender=fem|number=sing|case=prep\n\
             котором\tкоторый\tADJF\tgender=masc|number=sing|case=prep\n\
             о\tо\tPREP\t\n",
        );
        let valid = AnalysisContext::new("Книга, о которой", &morph);
        assert!(run_detector(&r, &ctx(&valid)).unwrap().is_empty());

        let invalid = AnalysisContext::new("Книга, о котором", &morph);
        let issues = run_detector(&r, &ctx(&invalid)).unwrap();
        assert_eq!(issues.len(), 1);
        let conflict = issues[0].proof.as_ref().unwrap().conflict().unwrap();
        assert_eq!(conflict.expected, vec!["Feminine"]);
        assert_eq!(conflict.observed, vec!["Masculine"]);
    }

    #[test]
    fn relative_clause_comma_detector_requires_predicate_and_provides_safe_fix() {
        let r = rule(Detector::MissingCommaBeforeRelativeClauseBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которая\tкоторый\tADJF\tgender=fem|number=sing|case=nom\n\
             работает\tработать\tVERB\tnumber=sing|person=3|tense=pres|mood=ind\n",
        );
        let analysis = AnalysisContext::new("Система которая работает", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some(", "));
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::PunctuationConflict)
        );

        let fragment = AnalysisContext::new("Система которая", &morph);
        assert!(run_detector(&r, &ctx(&fragment)).unwrap().is_empty());
    }

    #[test]
    fn relative_clause_comma_detector_handles_preposition_without_flagging_interrogative() {
        let r = rule(Detector::MissingCommaBeforeRelativeClauseBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             о\tо\tPREP\t\n\
             которой\tкоторый\tADJF\tgender=fem|number=sing|case=prep\n\
             говорили\tговорить\tVERB\tnumber=plur|tense=past|mood=ind\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=nom\n\
             час\tчас\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Книга о которой говорили", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some(", о "));

        let question = AnalysisContext::new("Который час?", &morph);
        assert!(run_detector(&r, &ctx(&question)).unwrap().is_empty());
    }

    #[test]
    fn relative_clause_closing_comma_detector_uses_inferred_main_predicate() {
        let r = rule(Detector::MissingCommaAfterRelativeClauseBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которая\tкоторый\tADJF\tgender=fem|number=sing|case=nom\n\
             работает\tработать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             стабильно\tстабильно\tADVB\t\n\
             готова\tготовый\tADJS\tADJS|gender=fem|number=sing\n",
        );
        let missing = AnalysisContext::new("Система, которая работает стабильно готова", &morph);
        let issues = run_detector(&r, &ctx(&missing)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some(", "));
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::PunctuationConflict)
        );

        let present = AnalysisContext::new("Система, которая работает стабильно, готова", &morph);
        assert!(run_detector(&r, &ctx(&present)).unwrap().is_empty());
    }

    #[test]
    fn postpositive_participle_detector_suppresses_unknown_immediate_right_head() {
        let r = rule(Detector::PostpositiveParticipleAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "команда\tкоманда\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             запрошенный\tзапросить\tPRTF\tPRTF|gender=masc|number=sing|case=nom|tense=past|voice=pass\n",
        );
        let analysis = AnalysisContext::new("команда, запрошенный gate", &morph);
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn relative_pronoun_detector_can_replace_proven_direct_object_case() {
        let r = rule(Detector::RelativePronounAntecedentAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=nom\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=acc|animacy=inan\n\
             которую\tкоторый\tADJF\tgender=fem|number=sing|case=acc|animacy=inan\n\
             использует\tиспользовать\tVERB\tVERB|tran|number=sing|person=3|tense=pres|mood=ind\n\
             оператор\tоператор\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        );
        let analysis = AnalysisContext::new("Система, который использует оператор", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Система, которую"));
        assert!(analysis.fact_store().disambiguation().eliminations.iter().any(|item| {
            item.constraint == crate::syntax::DisambiguationConstraint::RelativePronounObjectProjection
        }));
    }

    #[test]
    fn relative_pronoun_replacement_unifies_syncretic_cases_when_surface_is_unique() {
        let r = rule(Detector::RelativePronounAntecedentAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "документы\tдокумент\tNOUN\tnumber=plur|case=nom|animacy=inan\n\
             которое\tкоторый\tADJF\tgender=neut|number=sing|case=nom\n\
             которое\tкоторый\tADJF\tgender=neut|number=sing|case=acc|animacy=inan\n\
             которые\tкоторый\tADJF\tnumber=plur|case=nom\n\
             которые\tкоторый\tADJF\tnumber=plur|case=acc|animacy=inan\n\
             которых\tкоторый\tADJF\tnumber=plur|case=acc|animacy=anim\n\
             которых\tкоторый\tADJF\tnumber=plur|case=acc\n\
             подготовила\tподготовить\tVERB\tVERB|tran|gender=fem|number=sing|tense=past|mood=ind\n\
             команда\tкоманда\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Документы, которое подготовила команда", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Документы, которые"));
    }

    #[test]
    fn relative_pronoun_replacement_abstains_when_case_branches_need_different_surfaces() {
        let r = rule(Detector::RelativePronounAntecedentAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen\n\
             которого\tкоторый\tADJF\tgender=masc|number=sing|case=acc|animacy=anim\n\
             которой\tкоторый\tADJF\tgender=fem|number=sing|case=gen\n\
             которую\tкоторый\tADJF\tgender=fem|number=sing|case=acc|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Книга, которого", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert!(issues[0].replacement.is_none(), "{:?}", issues[0].replacement);
    }

    #[test]
    fn postpositive_participle_detector_keeps_unique_head_visible_for_case_error() {
        let r = rule(Detector::PostpositiveParticipleAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "книгу\tкнига\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             прочитанная\tпрочитать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|tense=past|voice=pass\n\
             прочитанную\tпрочитать\tPRTF\tPRTF|gender=fem|number=sing|case=acc|tense=past|voice=pass\n",
        );
        let analysis = AnalysisContext::new("Книгу, прочитанная вчера", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Книгу, прочитанную"));
    }

    #[test]
    fn relative_pronoun_case_role_detector_repairs_proven_subject_case() {
        let r = rule(Detector::RelativePronounCaseRoleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которой\tкоторый\tADJF\tgender=fem|number=sing|case=dat\n\
             которая\tкоторый\tADJF\tgender=fem|number=sing|case=nom\n\
             работает\tработать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );
        let analysis = AnalysisContext::new("Система, которой работает", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("которая"));
        let conflict = issues[0].proof.as_ref().unwrap().conflict().unwrap();
        assert_eq!(conflict.expected, vec!["Nominative"]);
        assert_eq!(conflict.observed, vec!["Dative"]);
    }

    #[test]
    fn relative_pronoun_case_role_detector_repairs_proven_direct_object_case() {
        let r = rule(Detector::RelativePronounCaseRoleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которой\tкоторый\tADJF\tgender=fem|number=sing|case=dat\n\
             которую\tкоторый\tADJF\tgender=fem|number=sing|case=acc|animacy=inan\n\
             использует\tиспользовать\tVERB\tVERB|tran|number=sing|person=3|tense=pres|mood=ind\n\
             оператор\tоператор\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        );
        let analysis = AnalysisContext::new("Система, которой использует оператор", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("которую"));
        let proof = issues[0].proof.as_ref().unwrap();
        assert!(proof.facts().iter().any(|fact| {
            fact.key == "relative_role" && fact.value == "direct_object"
        }));
    }

    #[test]
    fn relative_pronoun_case_role_detector_abstains_without_proven_role() {
        let r = rule(Detector::RelativePronounCaseRoleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которой\tкоторый\tADJF\tgender=fem|number=sing|case=dat\n\
             использует\tиспользовать\tVERB\tVERB|tran|number=sing|person=3|tense=pres|mood=ind\n\
             о\tо\tPREP\t\n",
        );
        let no_subject = AnalysisContext::new("Система, которой использует", &morph);
        assert!(run_detector(&r, &ctx(&no_subject)).unwrap().is_empty());

        let preposition = AnalysisContext::new("Система, о которой использует", &morph);
        assert!(run_detector(&r, &ctx(&preposition)).unwrap().is_empty());
    }

    #[test]
    fn relative_pronoun_case_role_uses_fronted_verb_preposition_government() {
        let r = rule(Detector::RelativePronounCaseRoleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             о\tо\tPREP\tindecl\n\
             которую\tкоторый\tADJF\tgender=fem|number=sing|case=acc|animacy=inan\n\
             которой\tкоторый\tADJF\tgender=fem|number=sing|case=prep\n\
             говорили\tговорить\tVERB\tVERB|intr|number=plur|tense=past|mood=ind\n",
        );
        let analysis = AnalysisContext::new("Книга, о которую говорили", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("которой"));
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::GovernmentConflict)
        );
    }

    #[test]
    fn postpositive_participle_case_fallback_rejects_preposition_governed_only_noun() {
        let r = rule(Detector::PostpositiveParticipleAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "в\tв\tPREP\t\n\
             приставке\tприставка\tNOUN\tgender=fem|number=sing|case=prep|animacy=inan\n\
             использующее\tиспользовать\tPRTF\tPRTF|gender=neut|number=sing|case=nom|tense=pres|voice=act\n",
        );
        let analysis = AnalysisContext::new("в приставке, использующее модель", &morph);
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }
