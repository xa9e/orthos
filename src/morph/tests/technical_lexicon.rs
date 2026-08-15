    #[test]
    fn technical_supplement_accepts_both_hash_spellings() {
        let lexicon = MorphLexicon::demo();
        for surface in ["хеш", "хеша", "хэш", "хэша"] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
    }

    #[test]
    fn technical_supplement_covers_frequent_engineering_nouns() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "релиз", "релиза", "баг", "бага", "фреймворки", "скриптов",
            "деплой", "деплоя", "фича", "фичи", "таймаут", "воркеры",
        ] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
    }

    #[test]
    fn curated_supplement_has_common_short_predicates_for_practical_prose() {
        let lexicon = MorphLexicon::demo();
        for surface in ["должен", "должна", "должны", "готова", "готовы", "доступен", "доступна", "совместимы"] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
    }

    #[test]
    fn technical_verb_supplement_covers_documentation_predicates() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "ходит", "отвечает", "публикует", "сохраняют", "запускаем",
            "использует", "поддерживают", "проверяли", "отправляет",
            "возвращает", "получаем", "обрабатывает",
        ] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
    }

    #[test]
    fn part_pos_tag_means_particle_not_participle() {
        let lexicon = MorphLexicon::parse_tsv(
            "не\tне\tPART\tdegree=pos\n\
             закрыт\tзакрыть\tPRTS\tgender=masc|number=sing|adj_form=short\n",
        );
        let ne = lexicon.analyze("не");
        assert_eq!(ne.len(), 1);
        assert_eq!(ne[0].pos, PartOfSpeech::Particle);
        let closed = lexicon.analyze("закрыт");
        assert_eq!(closed.len(), 1);
        assert_eq!(closed[0].pos, PartOfSpeech::Participle);
    }

    #[test]
    fn mixed_script_technical_compounds_project_russian_head_morphology() {
        let lexicon = MorphLexicon::demo();
        let nominative = lexicon.analyze("API-шлюз");
        assert!(nominative.iter().any(|analysis| {
            analysis.lemma == "API-шлюз"
                && analysis.pos == PartOfSpeech::Noun
                && analysis.features.case == Some(Case::Nominative)
        }));
        let forms = lexicon.analyses_for_lemma("API-шлюз");
        assert!(forms.iter().any(|analysis| {
            analysis.form == "API-шлюза"
                && analysis.features.case == Some(Case::Genitive)
        }));
        assert!(lexicon.analyze("JSON-ответа").iter().any(|analysis| {
            analysis.lemma == "JSON-ответ"
                && analysis.features.case == Some(Case::Genitive)
        }));
    }

    #[test]
    fn cloud_supplement_supports_common_platform_nouns() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "бакет", "бакета", "ноды", "реплике", "метрик", "трейсы",
            "брокера", "топика", "партиций", "конфиг", "манифесты",
            "секретов", "неймспейсе", "очередью", "инженер", "инженеров",
        ] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
        assert!(lexicon.analyze("S3-бакета").iter().any(|analysis| {
            analysis.lemma == "S3-бакет"
                && analysis.features.case == Some(Case::Genitive)
        }));
    }

    #[test]
    fn status_predicates_cover_common_engineering_prose() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "готов", "готова", "готовы", "создан", "создана", "созданы",
            "заполнен", "заполнена", "заполнены", "вырос", "выросла", "выросли",
        ] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
    }

    #[test]
    fn operations_supplement_covers_common_infrastructure_nouns() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "кэш", "кэша", "кеш", "кеша", "патч", "патчей", "ветка",
            "веток", "хост", "хостов", "порт", "портами",
        ] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
        for status in ["открыт", "открыта", "открыты", "закрыт", "закрыта", "закрыты"] {
            assert!(!lexicon.analyze(status).is_empty(), "missing {status}");
        }
    }

    #[test]
    fn common_technology_names_have_nominative_gender_for_agreement() {
        let lexicon = MorphLexicon::demo();
        for name in [
            "GitHub", "GitLab", "PostgreSQL", "Docker", "Kubernetes",
            "JavaScript", "TypeScript", "GraphQL", "Redis", "Prometheus", "Linux", "Rust", "Git",
        ] {
            assert!(lexicon.analyze(name).iter().any(|analysis| {
                analysis.pos == PartOfSpeech::Noun
                    && analysis.features.gender == Some(Gender::Masculine)
                    && analysis.features.case == Some(Case::Nominative)
            }), "missing nominative technology-name morphology for {name}");
        }
    }


    #[test]
    fn common_technical_abbreviations_have_nominative_gender_for_agreement() {
        let lexicon = MorphLexicon::demo();
        for name in ["API", "SDK", "JSON", "HTTP", "CLI", "UI"] {
            assert!(lexicon.analyze(name).iter().any(|analysis| {
                analysis.pos == PartOfSpeech::Noun
                    && analysis.features.gender == Some(Gender::Masculine)
                    && analysis.features.case == Some(Case::Nominative)
            }), "missing nominative abbreviation morphology for {name}");
        }
    }


    #[test]
    fn technical_reflexive_verbs_cover_service_lifecycle_prose() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "запускается", "запускаются", "подключается", "обновляется",
            "собирается", "публикуется", "сохраняется", "сохранялись",
        ] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
    }

    #[test]
    fn operations_supplement_covers_observability_and_delivery_nouns() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "мерж", "мержей", "сборка", "сборок", "алерт", "алертов",
            "дашборд", "дашбордами", "спан", "спанов", "инцидент",
            "инцидентам", "стейджинг", "стейджинге", "раннер", "раннеров",
        ] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
    }


    #[test]
    fn indeclinable_technical_nouns_keep_number_and_all_cases() {
        let lexicon = MorphLexicon::demo();
        for (surface, gender) in [
            ("ревью", Gender::Neuter),
            ("прокси", Gender::Masculine),
        ] {
            let analyses = lexicon.analyze(surface);
            assert!(!analyses.is_empty(), "missing {surface}");
            for number in [Number::Singular, Number::Plural] {
                for case in [
                    Case::Nominative,
                    Case::Genitive,
                    Case::Dative,
                    Case::Accusative,
                    Case::Instrumental,
                    Case::Prepositional,
                ] {
                    assert!(analyses.iter().any(|analysis| {
                        analysis.pos == PartOfSpeech::Noun
                            && analysis.features.gender == Some(gender)
                            && analysis.features.number == Some(number)
                            && analysis.features.case == Some(case)
                            && analysis
                                .features
                                .grammemes
                                .contains(&Grammeme::Indeclinable)
                    }), "missing {surface} {number:?} {case:?}");
                }
            }
        }
    }

    #[test]
    fn infrastructure_supplement_covers_common_system_nouns() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "артефакт", "артефактов", "сертификат", "сертификатами", "ключ",
            "ключей", "деплоймент", "деплойментов", "снапшот", "снапшотов",
            "бэкап", "бэкапами", "мьютекс", "мьютексов", "семафор", "семафорах",
            "сокет", "сокетов", "контроллер", "контроллеров", "роутер", "роутерами",
            "балансировщик", "балансировщиков", "кворум", "кворума", "сегмент",
            "сегментов", "офсет", "офсетам",
        ] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
    }


    #[test]
    fn developer_prose_supplements_cover_request_handler_and_workflow_terms() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "реквест", "реквестов", "респонс", "респонсами", "хендлер",
            "хендлеров", "стейдж", "стейджах", "воркфлоу",
        ] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
        let workflow = lexicon.analyze("воркфлоу");
        assert!(workflow.iter().all(|analysis| {
            analysis
                .features
                .grammemes
                .contains(&Grammeme::Indeclinable)
        }));
    }

    #[test]
    fn technical_abbreviations_are_indeclinable_across_number_and_case() {
        let lexicon = MorphLexicon::demo();
        for surface in ["API", "SDK", "JSON", "HTTP", "CLI", "UI"] {
            let analyses = lexicon.analyze(surface);
            for number in [Number::Singular, Number::Plural] {
                for case in [
                    Case::Nominative,
                    Case::Genitive,
                    Case::Dative,
                    Case::Accusative,
                    Case::Instrumental,
                    Case::Prepositional,
                ] {
                    assert!(analyses.iter().any(|analysis| {
                        analysis.pos == PartOfSpeech::Noun
                            && analysis.features.gender == Some(Gender::Masculine)
                            && analysis.features.number == Some(number)
                            && analysis.features.case == Some(case)
                            && analysis
                                .features
                                .grammemes
                                .contains(&Grammeme::Indeclinable)
                    }), "missing {surface} {number:?} {case:?}");
                }
            }
        }
    }


    #[test]
    fn common_technology_names_are_singular_indeclinables_across_cases() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "GitHub", "GitLab", "PostgreSQL", "Docker", "Kubernetes", "JavaScript",
            "TypeScript", "GraphQL", "Redis", "Prometheus", "Linux", "Rust", "Git",
        ] {
            let analyses = lexicon.analyze(surface);
            for case in [
                Case::Nominative,
                Case::Genitive,
                Case::Dative,
                Case::Accusative,
                Case::Instrumental,
                Case::Prepositional,
            ] {
                assert!(analyses.iter().any(|analysis| {
                    analysis.pos == PartOfSpeech::Noun
                        && analysis.features.gender == Some(Gender::Masculine)
                        && analysis.features.number == Some(Number::Singular)
                        && analysis.features.case == Some(case)
                        && analysis
                            .features
                            .grammemes
                            .contains(&Grammeme::Indeclinable)
                }), "missing {surface} {case:?}");
            }
            assert!(analyses.iter().all(|analysis| {
                analysis.features.number != Some(Number::Plural)
            }), "product name unexpectedly gained plural readings: {surface}");
        }
    }
