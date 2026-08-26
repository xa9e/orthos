    #[test]
    fn expanded_subject_predicate_detects_unknown_technical_past_gender() {
        let r = rule(Detector::SubjectPredicateAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Система остановился после обновления.", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement, None);
    }

    #[test]
    fn expanded_subject_predicate_detects_number_across_short_genitive_tail() {
        let r = rule(Detector::SubjectPredicateAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv("");
        let analysis = AnalysisContext::new("Модули приложения загружается при старте.", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement, None);
    }

    #[test]
    fn expanded_subject_predicate_handles_simple_pronoun_number_and_person() {
        let r = rule(Detector::SubjectPredicateAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv("");
        for text in ["Она синхронизировались.", "Мы работает.", "Я работает."] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
            assert_eq!(issues[0].replacement, None);
        }
    }

    #[test]
    fn expanded_subject_predicate_keeps_correct_controls_clean() {
        let r = rule(Detector::SubjectPredicateAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );
        for text in [
            "Система остановилась после обновления.",
            "Модули приложения загружаются при старте.",
            "Она работала.",
            "Мы работаем.",
            "Я работаю.",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert!(issues.is_empty(), "{text}: {issues:?}");
        }
    }

    #[test]
    fn expanded_subject_predicate_avoids_postposed_subject_and_collective_controls() {
        let r = rule(Detector::SubjectPredicateAgreementExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "врач\tврач\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        );
        for text in [
            "Запрос обработали сервисы.",
            "Большинство пользователей пришли.",
            "Врач пришла.",
            "Брат или сестра встретит тебя у входа.",
            "Обсудив детали и подписав договор, стороны обменялись копиями.",
            "Коллега предупредила нас об изменении расписания.",
            "Права 0640 дают владельцу чтение и запись.",
            "Серверы вижу ежедневно.",
            "Затем выполните проверку.",
            "Словосочетание потому что входит в перечень союзов.",
            "Мы повторили серию экспериментов на стенде.",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert!(issues.is_empty(), "{text}: {issues:?}");
        }
    }
