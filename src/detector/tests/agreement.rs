    #[test]
    fn detects_verb_government_through_fact_store() {
        let r = rule(Detector::VerbGovernmentBasic { message: "x".into() });
        let text = "ждать ответу";
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::GovernmentConflict)
        );
        assert!(analysis.summary().fact_store_cached);
    }

    #[test]
    fn agreement_detector_emits_diagnostic_proof() {
        let r = rule(Detector::NominalGroupModifierAgreementBasic { message: "x".into() });
        let text = "красивый машина";
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert!(!issues.is_empty());
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::AgreementConflict)
        );
    }

    #[test]
    fn modifier_head_detector_suggests_verified_modifier_replacement() {
        let r = rule(Detector::NominalGroupModifierAgreementBasic { message: "x".into() });
        let text = "Новый приказу";
        let morph = MorphLexicon::demo();
        let observed = morph.analyze("Новый").pop().expect("observed modifier");
        let target = ExpectedModifierForm {
            case: crate::morph::Case::Dative,
            number: crate::morph::Number::Singular,
            gender: Some(crate::morph::Gender::Masculine),
        };
        assert!(morph
            .analyses_for_lemma("новый")
            .iter()
            .any(|candidate| analysis_matches_modifier_target(candidate, &observed, target)));
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Новому приказу"));
    }

    #[test]
    fn modifier_replacement_preserves_positive_degree_in_linked_paradigm() {
        let r = rule(Detector::NominalGroupModifierAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "новый\tновый\tADJF\tADJF|Qual|masc|sing|nomn\tlemma:new\tparadigm:new\n\
             новому\tновый\tADJF\tADJF|Qual|masc|sing|datv\tlemma:new\tparadigm:new\n\
             новейшему\tновый\tADJF\tADJF|Qual|Supr|masc|sing|datv\tlemma:new\tparadigm:new\n\
             наиновейшему\tновый\tADJF\tADJF|Qual|Supr|masc|sing|datv\tlemma:new\tparadigm:new\n\
             приказу\tприказ\tNOUN\tNOUN|masc|sing|datv|inan\tlemma:order\tparadigm:order\n",
        );
        let analysis = AnalysisContext::new("Новый приказу", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Новому приказу"));
    }

    #[test]
    fn subject_predicate_detector_suggests_verified_past_tense_replacement() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let text = "Девочка пришёл";
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::AgreementConflict)
        );
        assert_eq!(issues[0].replacement.as_deref(), Some("Девочка пришла"));
    }


    #[test]
    fn subject_predicate_detector_repairs_postposed_subject_order() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind\n\
             пришла\tприйти\tVERB\tgender=fem|number=sing|tense=past|mood=ind\n\
             девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n",
        );
        let analysis = AnalysisContext::new("пришёл девочка", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("пришла девочка"));
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::AgreementConflict)
        );
    }

    #[test]
    fn postposed_subject_context_resolves_past_imperative_predicate_homonym() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "пришли\tприйти\tVERB\tnumber=plur|tense=past|mood=ind\n\
             пришли\tприслать\tVERB\tnumber=sing|mood=impr\n\
             пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind\n\
             студент\tстудент\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        );
        let analysis = AnalysisContext::new("пришли студент", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("пришёл студент"));
    }

    #[test]
    fn postposed_subject_context_does_not_promote_nom_acc_object_homonym() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "пришли\tприслать\tVERB\tnumber=sing|mood=impr\n\
             отчёт\tотчёт\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             отчёт\tотчёт\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("пришли отчёт", &morph);

        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn postposed_modified_subject_repairs_predicate_after_valid_nominal_group() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind\n\
             пришла\tприйти\tVERB\tgender=fem|number=sing|tense=past|mood=ind\n\
             новая\tновый\tADJ\tgender=fem|number=sing|case=nom|adj_form=full|degree=pos\n\
             студентка\tстудентка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n",
        );
        let analysis = AnalysisContext::new("пришёл новая студентка", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].replacement.as_deref(),
            Some("пришла новая студентка")
        );
    }

    #[test]
    fn postposed_modified_subject_does_not_use_incompatible_modifier_group() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind\n\
             новый\tновый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full|degree=pos\n\
             студентка\tстудентка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n",
        );
        let analysis = AnalysisContext::new("пришёл новый студентка", &morph);

        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn subject_predicate_detector_repairs_short_adjective_predicate_homonym() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             готов\tгот\tNOUN\tgender=masc|number=plur|case=acc|animacy=anim\n\
             готов\tгот\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\n\
             готов\tготовый\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             готова\tготовый\tADJ\tgender=fem|number=sing|adj_form=short|degree=pos\n",
        );
        let analysis = AnalysisContext::new("девочка готов", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("девочка готова"));
        let conflict = issues[0]
            .proof
            .as_ref()
            .and_then(|proof| proof.conflict())
            .expect("gender conflict");
        assert_eq!(conflict.expected, vec!["Feminine"]);
        assert_eq!(conflict.observed, vec!["Masculine"]);
    }

    #[test]
    fn subject_predicate_replacement_uses_irregular_dictionary_paradigm() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom\tlemma:girl\tparadigm:girl\n\
             дети\tребёнок\tNOUN\tnumber=plur|case=nom\tlemma:children\tparadigm:children\n\
             нёс\tнесу\tVERB\tgender=masc|number=sing|tense=past|aspect=impf\tlemma:carry\tparadigm:carry\n\
             несла\tнесу\tVERB\tgender=fem|number=sing|tense=past|aspect=impf\tlemma:carry\tparadigm:carry\n\
             несли\tнесу\tVERB\tnumber=plur|tense=past|aspect=impf\tlemma:carry\tparadigm:carry\n",
        );

        for (text, expected) in [
            ("Девочка нёс", "Девочка несла"),
            ("Дети нёс", "Дети несли"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();

            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn subject_predicate_replacement_uses_person_number_paradigm() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "мы\tмы\tNPRO\tnumber=plur|person=1|case=nom\tlemma:we\tparadigm:we\n\
             будет\tбыть\tVERB\tnumber=sing|person=3|tense=futr|mood=indc\tlemma:be\tparadigm:be\n\
             будем\tбыть\tVERB\tnumber=plur|person=1|tense=futr|mood=indc\tlemma:be\tparadigm:be\n",
        );
        let analysis = AnalysisContext::new("Мы будет", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Мы будем"));
    }

    #[test]
    fn subject_predicate_replacement_stays_silent_for_ambiguous_paradigms() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom\tlemma:girl\tparadigm:girl\n\
             делал\tделать\tVERB\tgender=masc|number=sing|tense=past\tlemma:do\tparadigm:do\n\
             делала\tделать\tVERB\tgender=fem|number=sing|tense=past\tlemma:do\tparadigm:do\n\
             делал\tделывать\tVERB\tgender=masc|number=sing|tense=past\tlemma:do-often\tparadigm:do-often\n\
             делывала\tделывать\tVERB\tgender=fem|number=sing|tense=past\tlemma:do-often\tparadigm:do-often\n",
        );
        let analysis = AnalysisContext::new("Девочка делал", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement, None);
    }

    #[test]
    fn subject_predicate_detector_allows_feminine_agreement_for_role_nouns_only() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "врач\tврач\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\tlemma:doctor\tparadigm:doctor\n\
             мальчик\tмальчик\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\tlemma:boy\tparadigm:boy\n\
             убийца\tубийца\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim|Ms-f\tlemma:killer\tparadigm:killer\n\
             коллега\tколлега\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim|Ms-f\tlemma:colleague\tparadigm:colleague\n\
             госсекретарь\tгоссекретарь\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\tlemma:secretary\tparadigm:secretary\n\
             девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\tlemma:girl\tparadigm:girl\n\
             пришла\tприйти\tVERB\tgender=fem|number=sing|tense=past\tlemma:come\tparadigm:come\n\
             пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past\tlemma:come\tparadigm:come\n\
             пришли\tприйти\tVERB\tnumber=plur|tense=past\tlemma:come\tparadigm:come\n",
        );

        let valid = AnalysisContext::new("Врач пришла", &morph);
        assert!(run_detector(&r, &ctx(&valid)).unwrap().is_empty());

        for text in [
            "Убийца пришёл",
            "Коллега пришёл",
            "Госсекретарь пришла",
        ] {
            let semantic_gender = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&semantic_gender)).unwrap().is_empty(), "{text}");
        }

        let lexical_gender = AnalysisContext::new("Мальчик пришла", &morph);
        assert_eq!(run_detector(&r, &ctx(&lexical_gender)).unwrap().len(), 1);
        let feminine_lexical_gender = AnalysisContext::new("Девочка пришёл", &morph);
        assert_eq!(
            run_detector(&r, &ctx(&feminine_lexical_gender)).unwrap().len(),
            1
        );

        let number_conflict = AnalysisContext::new("Врач пришли", &morph);
        assert_eq!(run_detector(&r, &ctx(&number_conflict)).unwrap().len(), 1);
    }
