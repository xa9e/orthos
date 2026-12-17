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
    fn expanded_relative_pronoun_detector_handles_nested_possessive_gender_with_modifier() {
        let r = rule(Detector::RelativePronounAntecedentAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "крупная\tкрупный\tADJF\tgender=fem|number=sing|case=nom\n\
             система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             версия\tверсия\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen\n\
             которой\tкоторый\tADJF\tgender=fem|number=sing|case=gen\n\
             хранится\tхраниться\tVERB\tnumber=sing|person=3|tense=pres|mood=ind\n",
        );
        let analysis = AnalysisContext::new("Крупная система, версия которого хранится", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("система, версия которой"));
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::AgreementConflict)
        );
    }

    #[test]
    fn expanded_relative_pronoun_detector_handles_nested_possessive_number() {
        let r = rule(Detector::RelativePronounAntecedentAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "сертификаты\tсертификат\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n\
             срок\tсрок\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             действия\tдействие\tNOUN\tgender=neut|number=sing|case=gen|animacy=inan\n\
             которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen\n\
             которых\tкоторый\tADJF\tnumber=plur|case=gen\n\
             истекает\tистекать\tVERB\tnumber=sing|person=3|tense=pres|mood=ind\n",
        );
        let analysis = AnalysisContext::new("Сертификаты, срок действия которого истекает", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Сертификаты, срок действия которых"));
    }

    #[test]
    fn a_missing_genitive_in_the_paradigm_cannot_license_an_accusative_repair() {
        let r = rule(Detector::RelativePronounAntecedentAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             код\tкод\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             код\tкод\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
             которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen|adj_form=full\n\
             которую\tкоторый\tADJF\tgender=fem|number=sing|case=acc|adj_form=full\n\
             хранится\tхраниться\tVERB\tnumber=sing|person=3|tense=pres|mood=ind|intr\n",
        );
        let analysis = AnalysisContext::new("Система, код которого хранится", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert!(issues[0].replacement.is_none(), "{issues:?}");
    }

    #[test]
    fn expanded_relative_pronoun_detector_handles_sparse_nested_technical_context() {
        let r = rule(Detector::RelativePronounAntecedentAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen\n",
        );
        let analysis = AnalysisContext::new(
            "Сертификаты, срок действия которого истекает завтра, нужно заменить",
            &morph,
        );
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert!(issues[0].replacement.is_none());
    }

    #[test]
    fn expanded_relative_pronoun_detector_recovers_soft_sign_plural_from_known_singular() {
        let r = rule(Detector::RelativePronounAntecedentAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "модуль\tмодуль\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen\n",
        );
        let analysis = AnalysisContext::new(
            "Модули, конфигурация которого хранится отдельно, загружаются",
            &morph,
        );
        assert_eq!(run_detector(&r, &ctx(&analysis)).unwrap().len(), 1);
    }

    #[test]
    fn expanded_relative_pronoun_detector_does_not_guess_indeclinable_i_form() {
        let r = rule(Detector::RelativePronounAntecedentAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen\n",
        );
        let analysis = AnalysisContext::new(
            "Такси, конфигурация которого хранится отдельно, ожидает водителя",
            &morph,
        );
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn expanded_relative_pronoun_detector_abstains_on_ambiguous_outer_antecedent() {
        let r = rule(Detector::RelativePronounAntecedentAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             автора\tавтор\tNOUN\tgender=masc|number=sing|case=gen|animacy=anim\n\
             биография\tбиография\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen\n\
             появилась\tпоявиться\tVERB\tgender=fem|number=sing|tense=past|mood=ind\n",
        );
        let analysis = AnalysisContext::new("Книга автора, биография которого появилась", &morph);
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn basic_relative_pronoun_detector_does_not_skip_over_unknown_technical_head() {
        let r = rule(Detector::RelativePronounAntecedentAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "документация\tдокументация\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             описывает\tописывать\tVERB\tnumber=sing|person=3|tense=pres|mood=ind\n\
             для\tдля\tPREP\t\n\
             которых\tкоторый\tADJF\tnumber=plur|case=gen\n\
             меняет\tменять\tVERB\tnumber=sing|person=3|tense=pres|mood=ind\n",
        );
        let analysis = AnalysisContext::new(
            "Документация описывает параметры, для которых версия меняет значение",
            &morph,
        );
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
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
    fn relative_clause_expanded_opening_handles_surface_predicate_and_multi_token_antecedent() {
        let r = rule(Detector::MissingCommaBeforeRelativeClauseExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "новый\tновый\tADJF\tgender=masc|number=sing|case=nom\n\
             сервер\tсервер\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=nom\n",
        );
        let analysis = AnalysisContext::new("Новый сервер который перезапускается", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].span, Span::new(23, 23));
        assert_eq!(issues[0].replacement.as_deref(), Some(","));
    }

    #[test]
    fn relative_clause_expanded_closing_handles_simple_two_predicate_boundary() {
        let r = rule(Detector::MissingCommaAfterRelativeClauseExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "модуль\tмодуль\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             в\tв\tPREP\t\n\
             котором\tкоторый\tADJF\tgender=masc|number=sing|case=prep\n\
             кэш\tкэш\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new(
            "Модуль, в котором хранится кэш перезапускается автоматически",
            &morph,
        );
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].span, Span::new(55, 55));
        assert_eq!(issues[0].replacement.as_deref(), Some(","));
    }

    #[test]
    fn relative_clause_expanded_handles_embedded_multi_token_relative_boundaries() {
        let opening = rule(Detector::MissingCommaBeforeRelativeClauseExpanded { message: "x".into() });
        let closing = rule(Detector::MissingCommaAfterRelativeClauseExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "новый\tновый\tADJF\tgender=masc|number=sing|case=nom\n\
             сервер\tсервер\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=nom\n",
        );
        let text = "Когда новый сервер который отвечает стабильно перезапускается, оператор ждёт";
        let analysis = AnalysisContext::new(text, &morph);
        let opening_issues = run_detector(&opening, &ctx(&analysis)).unwrap();
        assert_eq!(opening_issues.len(), 1);
        assert_eq!(opening_issues[0].span.start, text.find(" который").unwrap());
        let closing_issues = run_detector(&closing, &ctx(&analysis)).unwrap();
        assert_eq!(closing_issues.len(), 1);
        assert_eq!(closing_issues[0].span.start, text.find(" перезапускается").unwrap());
    }

    #[test]
    fn relative_clause_expanded_closing_accepts_syntax_proven_punctuated_nested_clause() {
        let r = rule(Detector::MissingCommaAfterRelativeClauseExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=nom\n\
             подтверждает\tподтверждать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             операция\tоперация\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             завершилась\tзавершиться\tVERB\tintr|number=sing|person=3|tense=past|mood=ind|verb_form=finite\n\
             публикует\tпубликовать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             результат\tрезультат\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n",
        );
        let text = "Сервис, который подтверждает, что операция завершилась публикует результат";
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].span.start, text.find(" публикует").unwrap());
        assert_eq!(issues[0].replacement.as_deref(), Some(","));
    }

    #[test]
    fn relative_clause_expanded_closing_accepts_syntax_proven_multiword_nested_clause() {
        let r = rule(Detector::MissingCommaAfterRelativeClauseExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=nom\n\
             запускается\tзапускаться\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             миграции\tмиграция\tNOUN\tgender=fem|number=plur|case=nom|animacy=inan\n\
             завершились\tзавершиться\tVERB\tintr|number=plur|person=3|tense=past|mood=ind|verb_form=finite\n\
             публикует\tпубликовать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             результат\tрезультат\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n",
        );
        let text = "Сервис, который запускается потому что миграции завершились публикует результат";
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].span.start, text.find(" публикует").unwrap());
        assert_eq!(issues[0].replacement.as_deref(), Some(","));
    }

    #[test]
    fn relative_clause_expanded_abstains_on_nonrelative_which_code_and_unreliable_nested_body() {
        let opening = rule(Detector::MissingCommaBeforeRelativeClauseExpanded { message: "x".into() });
        let closing = rule(Detector::MissingCommaAfterRelativeClauseExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "сервер\tсервер\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=nom\n\
             день\tдень\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             после\tпосле\tPREP\t\n\
             того\tтот\tNPRO\tgender=neut|number=sing|case=gen\n\
             как\tкак\tCONJ\t\n",
        );
        let nonrelative = AnalysisContext::new("Сервер который день работает без перерыва", &morph);
        assert!(run_detector(&opening, &ctx(&nonrelative)).unwrap().is_empty());
        let english = AnalysisContext::new("service which retries requests", &morph);
        assert!(run_detector(&opening, &ctx(&english)).unwrap().is_empty());
        let code = AnalysisContext::new("Сервис `который перезапускается` описан ниже", &morph);
        assert!(run_detector(&opening, &ctx(&code)).unwrap().is_empty());
        let markup = AnalysisContext::new("Сервис **который перезапускается** описан ниже", &morph);
        assert!(run_detector(&opening, &ctx(&markup)).unwrap().is_empty());
        let nested = AnalysisContext::new(
            "Сервис, который запускается после того как миграции завершены публикуется",
            &morph,
        );
        assert!(run_detector(&closing, &ctx(&nested)).unwrap().is_empty());
    }

    #[test]
    fn basic_relative_closing_comma_moves_before_main_clause_negation_particle() {
        let r = rule(Detector::MissingCommaAfterRelativeClauseBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "метод\tметод\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=nom\n\
             возвращает\tвозвращать\tVERB\tnumber=sing|person=3|tense=pres|mood=ind\n\
             результат\tрезультат\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
             не\tне\tPRCL\t\n\
             скрывает\tскрывать\tVERB\tnumber=sing|person=3|tense=pres|mood=ind\n",
        );
        let text = "Метод который возвращает результат не скрывает";
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        let gap_start = text.find(" не").unwrap();
        assert_eq!(issues[0].span, Span::new(gap_start, gap_start + 1));
        assert_eq!(issues[0].replacement.as_deref(), Some(", "));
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

    #[test]
    fn expanded_participle_detector_reports_gender_conflict_across_instrumental_agent() {
        let r = rule(Detector::ParticipleAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "созданная\tсоздать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             созданный\tсоздать\tPRTF\tPRTF|gender=masc|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             системой\tсистема\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n\
             файл\tфайл\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Созданная системой файл", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Созданный системой файл"));
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::AgreementConflict)
        );
    }

    #[test]
    fn expanded_participle_detector_reports_number_and_case_conflicts_with_dependents() {
        let r = rule(Detector::ParticipleAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "созданный\tсоздать\tPRTF\tPRTF|gender=masc|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             созданные\tсоздать\tPRTF\tPRTF|number=plur|case=nom|adj_form=full|tense=past|voice=pass\n\
             созданному\tсоздать\tPRTF\tPRTF|gender=masc|number=sing|case=dat|adj_form=full|tense=past|voice=pass\n\
             в\tв\tPREP\t\n\
             системе\tсистема\tNOUN\tgender=fem|number=sing|case=prep|animacy=inan\n\
             системой\tсистема\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n\
             файлы\tфайл\tNOUN\tnumber=plur|case=nom|animacy=inan\n\
             файлу\tфайл\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n",
        );

        let number = AnalysisContext::new("Созданный системой файлы", &morph);
        let issues = run_detector(&r, &ctx(&number)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Созданные системой файлы"));

        let case = AnalysisContext::new("Созданный системой файлу", &morph);
        let issues = run_detector(&r, &ctx(&case)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Созданному системой файлу"));
    }

    #[test]
    fn expanded_participle_detector_yields_to_typed_postpositive_attachment() {
        let r = rule(Detector::ParticipleAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "книгу\tкнига\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             прочитанную\tпрочитать\tPRTF\tPRTF|gender=fem|number=sing|case=acc|adj_form=full|tense=past|voice=pass\n\
             вчера\tвчера\tADVB\t\n\
             студент\tстудент\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             вернул\tвернуть\tVERB\tVERB|tran|gender=masc|number=sing|tense=past|mood=ind\n",
        );
        let analysis = AnalysisContext::new("Книгу, прочитанную вчера студент вернул.", &morph);
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn expanded_participle_detector_accepts_agreeing_technical_nominal_chain() {
        let r = rule(Detector::ParticipleAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "созданный\tсоздать\tPRTF\tPRTF|gender=masc|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             системой\tсистема\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n\
             файл\tфайл\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             проекта\tпроект\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Созданный системой файл проекта", &morph);
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn expanded_participle_detector_abstains_on_adjective_participle_homonym_and_short_form() {
        let r = rule(Detector::ParticipleAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "сохраненная\tсохранить\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             сохраненная\tсохраненный\tADJF\tgender=fem|number=sing|case=nom|adj_form=full\n\
             создан\tсоздать\tPRTS\tPRTS|gender=masc|number=sing|adj_form=short|tense=past|voice=pass\n\
             системой\tсистема\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n\
             файл\tфайл\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let homonym = AnalysisContext::new("Сохраненная системой файл", &morph);
        assert!(run_detector(&r, &ctx(&homonym)).unwrap().is_empty());
        let short = AnalysisContext::new("Создан системой файл", &morph);
        assert!(run_detector(&r, &ctx(&short)).unwrap().is_empty());
    }

    #[test]
    fn expanded_participle_detector_leaves_bounded_two_modifier_group_to_nominal_rule() {
        let expanded = rule(Detector::ParticipleAgreementExpanded { message: "x".into() });
        let nominal = rule(Detector::NominalGroupModifierAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "созданная\tсоздать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             новый\tновый\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             файл\tфайл\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Созданная новый файл", &morph);
        assert!(run_detector(&expanded, &ctx(&analysis)).unwrap().is_empty());
        assert_eq!(run_detector(&nominal, &ctx(&analysis)).unwrap().len(), 1);
    }

    #[test]
    fn expanded_participle_detector_abstains_on_unknown_head_and_compound_np_ambiguity() {
        let r = rule(Detector::ParticipleAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "созданная\tсоздать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             созданного\tсоздать\tPRTF\tPRTF|gender=masc|number=sing|case=gen|adj_form=full|tense=past|voice=pass\n\
             системой\tсистема\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n\
             ночью\tночь\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n\
             файл\tфайл\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             проекта\tпроект\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n",
        );
        let unknown = AnalysisContext::new("Созданная системой qzxfile", &morph);
        assert!(run_detector(&r, &ctx(&unknown)).unwrap().is_empty());

        let ambiguous = AnalysisContext::new("Созданного ночью файл проекта", &morph);
        assert!(run_detector(&r, &ctx(&ambiguous)).unwrap().is_empty());
    }

    #[test]
    fn expanded_participle_detector_does_not_duplicate_adjacent_prepositive_rule() {
        let r = rule(Detector::ParticipleAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "созданная\tсоздать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             файл\tфайл\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Созданная файл", &morph);
        assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty());
    }

    #[test]
    fn basic_postpositive_participle_rule_still_handles_files_created_by_system_chain() {
        let r = rule(Detector::PostpositiveParticipleAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "файлы\tфайл\tNOUN\tnumber=plur|case=nom|animacy=inan\n\
             созданный\tсоздать\tPRTF\tPRTF|gender=masc|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             созданные\tсоздать\tPRTF\tPRTF|number=plur|case=nom|adj_form=full|tense=past|voice=pass\n\
             системой\tсистема\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Файлы, созданный системой", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Файлы, созданные"));
    }
