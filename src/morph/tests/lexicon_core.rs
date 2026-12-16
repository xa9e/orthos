    #[test]
    fn parses_demo_lexicon_into_typed_features() {
        let lexicon = MorphLexicon::parse_tsv(
            "красивый\tкрасивый\tADJ\tgender=masc|number=sing|case=nom|animacy=inan\n\
             дом\tдом\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let adj = first(&lexicon, "Красивый");
        let noun = first(&lexicon, "дом");

        assert_eq!(adj.pos, PartOfSpeech::Adjective);
        assert_eq!(adj.features.gender, Some(Gender::Masculine));
        assert_eq!(noun.features.case, Some(Case::Nominative));
        assert!(can_agree_as_adj_noun(&adj, &noun));
    }

    #[test]
    fn curated_project_supplement_merges_without_losing_primary_ambiguity() {
        let mut lexicon = MorphLexicon::parse_tsv_with_metadata(
            "колу\tкол\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\tprimary:kol\tprimary:paradigm:kol\tprimary\n",
            DictionaryMetadata::curated_project("primary", "Primary fixture"),
        )
        .expect("primary fixture parses");
        assert_eq!(lexicon.analyze("колу").len(), 1);

        lexicon.merge(MorphLexicon::curated_project_supplement());
        let analyses = lexicon.analyze("колу");
        assert!(analyses.iter().any(|analysis| {
            analysis.lemma == "кол"
                && analysis.source_id.as_ref().is_some_and(|source| source.as_str() == "primary")
        }));
        assert!(analyses.iter().any(|analysis| {
            analysis.lemma == "кола"
                && analysis.features.case == Some(Case::Accusative)
                && analysis.source_id.as_ref().is_some_and(|source| {
                    source.as_str() == "project.curated_morph_supplement"
                })
        }));
        assert_eq!(
            lexicon
                .metadata()
                .iter()
                .filter(|metadata| metadata.source_id.as_str() == "project.curated_morph_supplement")
                .count(),
            1
        );
        assert!(lexicon
            .analyses_for_lemma("центромера")
            .iter()
            .any(|analysis| {
                analysis.features.number == Some(Number::Plural)
                    && analysis.features.case == Some(Case::Nominative)
            }));
    }

    #[test]
    fn curated_project_supplement_merge_is_idempotent_and_updates_lemma_index() {
        let mut lexicon = MorphLexicon::parse_tsv(
            "дом\tдом\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let _ = lexicon.analyses_for_lemma("дом");
        assert!(lexicon.lemma_index.get().is_some());
        lexicon.merge(MorphLexicon::curated_project_supplement());
        assert!(lexicon.lemma_index.get().is_some());
        let first_len = lexicon.len();
        lexicon.merge(MorphLexicon::curated_project_supplement());
        assert_eq!(lexicon.len(), first_len);
        assert_eq!(
            lexicon
                .metadata()
                .iter()
                .filter(|metadata| metadata.source_id.as_str() == "project.curated_morph_supplement")
                .count(),
            1
        );
    }

    #[test]
    fn lemma_lookup_builds_one_lazy_locator_index_without_stale_analysis_copies() {
        let mut lexicon = MorphLexicon::parse_tsv(
            "пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past\n\
             пришла\tприйти\tVERB\tgender=fem|number=sing|tense=past\n",
        );
        assert!(lexicon.lemma_index.get().is_none());

        let first = lexicon.analyses_for_lemma("прийти");
        let index_ptr = lexicon
            .lemma_index
            .get()
            .expect("lemma index initializes") as *const _;
        assert_eq!(first.len(), 2);

        let stress = StressRecord::new(
            "пришла",
            StressInfo {
                availability: StressAvailability::Available,
                stressed_form: Some("пришла́".to_owned()),
            },
        );
        assert_eq!(lexicon.attach_stress_records(&[stress]), 1);
        let second = lexicon.analyses_for_lemma("прийти");

        assert_eq!(
            lexicon.lemma_index.get().expect("lemma index is reused") as *const _,
            index_ptr
        );
        assert!(second.iter().any(|analysis| {
            analysis.form == "пришла"
                && analysis.stress.stressed_form.as_deref() == Some("пришла́")
        }));
    }

    #[test]
    fn kafka_and_job_slash_retry_terms_have_typed_morphology() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "консьюмер", "консьюмеров", "продюсер", "продюсерами",
            "ретрай", "ретраев", "джоба", "джобами",
            "увеличен", "увеличены", "выполнен", "выполнены", "завершён", "завершены",
        ] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
    }

    #[test]
    fn technical_government_vocabulary_has_full_case_and_verb_paradigms() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "клиент", "клиентом", "документацию", "документации",
            "контракт", "контракту", "следует", "следовали",
            "соответствует", "соответствовали",
        ] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
    }

    #[test]
    fn technical_ops_paradigms_preserve_surface_homonymy() {
        let lexicon = MorphLexicon::demo();
        let docs = lexicon.analyze("документации");
        for case in [Case::Genitive, Case::Dative, Case::Prepositional] {
            assert!(docs.iter().any(|analysis| {
                analysis.lemma == "документация" && analysis.features.case == Some(case)
            }), "missing документации/{case:?}: {docs:?}");
        }
        let jobs = lexicon.analyze("джобы");
        assert!(jobs.iter().any(|analysis| analysis.features.number == Some(Number::Singular) && analysis.features.case == Some(Case::Genitive)));
        assert!(jobs.iter().any(|analysis| analysis.features.number == Some(Number::Plural) && analysis.features.case == Some(Case::Nominative)));
        for surface in ["консьюмер", "продюсер", "ретрай", "клиент", "контракт"] {
            let analyses = lexicon.analyze(surface);
            assert!(analyses.iter().any(|analysis| analysis.features.case == Some(Case::Nominative)), "{surface}: {analyses:?}");
            assert!(analyses.iter().any(|analysis| analysis.features.case == Some(Case::Accusative)), "{surface}: {analyses:?}");
        }
    }

    #[test]
    fn project_preference_selects_curated_readings_without_deleting_external_ambiguity() {
        let mut lexicon = MorphLexicon::parse_tsv_with_metadata(
            "форма\tвнешний\tNOUN\tcase=nom\texternal:1\texternal:p\texternal\n",
            DictionaryMetadata::curated_project("external", "External fixture"),
        )
        .unwrap();
        let project = MorphLexicon::parse_tsv_with_metadata(
            "форма\tпроектный\tVERB\tmood=imp|person=2|verb_form=finite\tproject:test\tproject:test\tproject.test\n",
            DictionaryMetadata::curated_project("project.test", "Project fixture"),
        )
        .unwrap();
        lexicon.merge(project);
        let all = lexicon.analyze("форма");
        assert_eq!(all.len(), 2);
        let preferred = prefer_project_analyses(all.clone());
        assert_eq!(preferred.len(), 1);
        assert_eq!(preferred[0].source_id.as_ref().unwrap().as_str(), "project.test");
        assert!(all.iter().any(|analysis| analysis.source_id.as_ref().unwrap().as_str() == "external"));
    }

    #[test]
    fn developer_language_supplement_covers_frequent_project_vocabulary() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "фикстура", "фикстурами", "валидация", "валидацией",
            "дизамбигуация", "блокеров", "валидатор", "типографикой",
            "токенизацию", "оркестрацией", "дедупликации", "сериализация",
            "алиасы", "контрпримеров", "теггеров", "клитик",
            "валидирует", "токенизируют", "коммитит", "коммитили",
        ] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
    }

    #[test]
    fn runtime_tooling_supplement_covers_common_engineering_nouns() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "бэкенд", "бэкендов", "фронтенд", "фронтенда",
            "рантайм", "рантаймах", "раннер", "раннеры", "линтер",
            "линтерами", "билдер", "бенчмарков", "сайдкар", "сайдкарами",
            "оффсет", "оффсетов", "хэндлер", "хэндлерами",
        ] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
    }

    #[test]
    fn technical_short_adjectives_cover_validation_and_consistency_prose() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "валиден", "валидна", "валидны", "невалиден", "невалидна",
            "идемпотентен", "идемпотентна", "идемпотентны",
            "консистентен", "консистентна", "консистентны",
        ] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
    }

    #[test]
    fn observability_supplement_covers_common_sre_nouns() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "алерт", "алертов", "дашборд", "дашбордах", "лейбл", "лейблами",
            "трейс", "трейсов", "спан", "спанами", "экспортер", "экспортеров",
            "активен", "активны", "добавлен", "добавлены",
        ] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
    }

    #[test]
    fn runtime_supplement_covers_deploy_and_incident_vocabulary() {
        let lexicon = MorphLexicon::demo();
        for surface in [
            "эндпоинт", "эндпоинтов", "роллаут", "роллаутами", "ролбэк",
            "ролбэков", "фолбэк", "фолбэками", "апстрим", "апстримах",
            "даунстрим", "даунстримов",
        ] {
            assert!(!lexicon.analyze(surface).is_empty(), "missing {surface}");
        }
    }

    #[test]
    fn sre_metric_tokens_have_nominative_gender_for_agreement() {
        let lexicon = MorphLexicon::demo();
        for token in ["SLO", "SLI", "RTO", "RPO", "RPS", "QPS", "p50", "p95", "p99"] {
            assert!(lexicon.analyze(token).iter().any(|analysis| {
                analysis.pos == PartOfSpeech::Noun
                    && analysis.features.gender == Some(Gender::Masculine)
                    && analysis.features.case == Some(Case::Nominative)
            }), "missing SRE metric morphology for {token}");
        }
    }

    #[test]
    fn common_gerund_with_doubled_letter_is_not_reduced_to_pronoun() {
        let lexicon = MorphLexicon::demo();
        assert!(lexicon.analyze("меняя").iter().any(|analysis| {
            analysis.lemma == "менять" && analysis.pos == PartOfSpeech::Gerund
        }));
    }

    #[test]
    fn common_double_n_adverbs_are_known_words_not_typo_collapses() {
        let lexicon = MorphLexicon::demo();
        for surface in ["детерминированно", "доказанно"] {
            assert!(lexicon.analyze(surface).iter().any(|analysis| {
                analysis.pos == PartOfSpeech::Adverb
            }), "missing adverb {surface}");
        }
    }

#[test]
fn bundled_demo_contains_tsya_correction_forms() {
    let lexicon = MorphLexicon::demo();
    let infinitive = lexicon.analyze("учиться");
    assert!(infinitive.iter().any(|analysis| {
        analysis.pos == PartOfSpeech::Verb
            && analysis.features.verb_form == Some(VerbForm::Infinitive)
    }));
    let finite = lexicon.analyze("учится");
    assert!(finite.iter().any(|analysis| {
        analysis.pos == PartOfSpeech::Verb
            && analysis.features.person == Some(Person::Third)
            && analysis.features.number == Some(Number::Singular)
    }));
}

#[test]
fn curated_supplement_recovers_first_person_nominative_pronoun_ya() {
    let mut lexicon = MorphLexicon::parse_tsv(
        "я\tя\tNOUN\tgender=common|number=sing|case=nom|animacy=inan|Name|Abbr\n",
    );
    lexicon.merge(MorphLexicon::curated_project_supplement());
    let preferred = prefer_project_analyses(lexicon.analyze("Я"));
    assert!(preferred.iter().any(|analysis| {
        analysis.pos == PartOfSpeech::Pronoun
            && analysis.lemma == "я"
            && analysis.features.case == Some(Case::Nominative)
            && analysis.features.number == Some(Number::Singular)
            && analysis.features.person == Some(Person::First)
    }));
}
