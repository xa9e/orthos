    #[test]
    fn verb_government_seed_registry_loads_direct_and_prepositional_entries() {
        let registry = VerbGovernmentRegistry::russian_seed();

        assert!(registry.len() >= 28);
        assert_eq!(
            registry.direct_cases_for_lemma("проверять"),
            [Case::Accusative].into_iter().collect()
        );
        assert_eq!(
            registry.direct_cases_for_lemma("ждать"),
            [Case::Genitive, Case::Accusative].into_iter().collect()
        );
        assert_eq!(
            registry.direct_cases_for_lemma("угрожать"),
            [Case::Dative, Case::Instrumental].into_iter().collect()
        );
        let entries = registry.prepositional_entries_for_lemma("говорить");
        assert!(entries.iter().any(|entry| {
            entry.preposition.as_deref() == Some("о")
                && entry.allowed_cases.contains(&Case::Prepositional)
        }));
    }

    #[test]
    fn verb_government_seed_parser_rejects_bad_prepositional_rows() {
        let seed = "говорить\tprepositional_object\t\tprep\tproject.test\tmissing preposition\n";
        let error = VerbGovernmentRegistry::parse_seed_tsv(seed).unwrap_err();

        assert!(error.message.contains("must specify preposition"));
    }

    #[test]
    fn verb_government_seed_parser_rejects_unknown_cases() {
        let seed = "говорить\tprepositional_object\tо\tweird\tproject.test\tbad case\n";
        let error = VerbGovernmentRegistry::parse_seed_tsv(seed).unwrap_err();

        assert!(error.message.contains("unknown case"));
    }

    #[test]
    fn verb_government_seed_parser_rejects_duplicate_keys() {
        let seed = "говорить\tprepositional_object\tо\tprep\tproject.test\tnote\n\
                    говорить\tprepositional_object\tо\tprep\tproject.test\tnote\n";
        let error = VerbGovernmentRegistry::parse_seed_tsv(seed).unwrap_err();

        assert!(error.message.contains("duplicate"));
    }

    #[test]
    fn verb_government_fixtures_cover_builtin_seed_rows() {
        let registry = VerbGovernmentRegistry::russian_seed();
        let fixtures = VerbGovernmentFixtureSet::russian_seed();

        assert_eq!(fixtures.len(), registry.len());
        for entry in registry.entries() {
            let key = VerbGovernmentKey::from_government(entry);
            assert!(
                fixtures.contains_key(&key),
                "missing verb-government fixture for {:?}",
                key
            );
        }
    }

    #[test]
    fn verb_government_fixture_parser_rejects_duplicate_keys() {
        let fixtures = concat!(
            "ждать\tdirect_object\t\tждать ответа\tждать ответу\tждать ответу\n",
            "ждать\tdirect_object\t\tждать ответа\tждать ответу\tждать ответу\n",
        );
        let error = VerbGovernmentFixtureSet::parse_tsv(fixtures).unwrap_err();

        assert!(error.message.contains("duplicate fixture"));
    }

    #[test]
    fn verb_government_fixture_parser_rejects_bad_excerpt() {
        let fixtures = "ждать\tdirect_object\t\tждать ответа\tждать ответу\tдругая строка\n";
        let error = VerbGovernmentFixtureSet::parse_tsv(fixtures).unwrap_err();

        assert!(error.message.contains("invalid_excerpt"));
    }


    #[test]
    fn verb_government_false_positive_fixtures_load_builtin_rows() {
        let fixtures = VerbGovernmentFalsePositiveFixtureSet::russian_seed();

        assert!(!fixtures.is_empty());
        assert!(fixtures.fixtures().iter().any(|fixture| {
            fixture.id == "direct_speech_prepositional"
                && fixture.key.lemma == "говорить"
                && fixture.expected_blocker.as_deref() == Some("DirectSpeechBoundary")
        }));
        assert!(fixtures.fixtures().iter().any(|fixture| {
            fixture.id == "recipient_before_prepositional"
                && fixture.key.lemma == "читать"
                && fixture.expected_blocker.as_deref() == Some("CompetingRecipientRole")
        }));
    }

    #[test]
    fn verb_government_false_positive_parser_rejects_duplicate_ids() {
        let fixtures = concat!(
            "fp1	ждать	direct_object		ждать ответу	ждать ответу		reason
",
            "fp1	ждать	direct_object		ждать ответу	ждать ответу		reason
",
        );
        let error = VerbGovernmentFalsePositiveFixtureSet::parse_tsv(fixtures).unwrap_err();

        assert!(error.message.contains("duplicate false-positive fixture id"));
    }

    #[test]
    fn verb_government_false_positive_parser_rejects_bad_excerpt() {
        let fixtures = "fp1	ждать	direct_object		ждать ответу	другая строка		reason
";
        let error = VerbGovernmentFalsePositiveFixtureSet::parse_tsv(fixtures).unwrap_err();

        assert!(error.message.contains("forbidden_excerpt"));
    }


    #[test]
    fn verb_government_false_positive_parser_rejects_unknown_blocker() {
        let fixtures = "fp1	ждать	direct_object		ждать ответу	ждать ответу	MagicBoundary	reason
";
        let error = VerbGovernmentFalsePositiveFixtureSet::parse_tsv(fixtures).unwrap_err();

        assert!(error.message.contains("unknown expected_blocker"));
    }

    #[test]
    fn verb_government_false_positive_fixtures_include_clause_boundaries() {
        let fixtures = VerbGovernmentFalsePositiveFixtureSet::russian_seed();

        assert!(fixtures.fixtures().iter().any(|fixture| {
            fixture.id == "clause_marker_direct"
                && fixture.key.lemma == "проверять"
                && fixture.expected_blocker.as_deref() == Some("ClauseBoundary")
        }));
    }

    #[test]
    fn technical_static_and_with_complements_are_in_seed() {
        let registry = VerbGovernmentRegistry::russian_seed();
        for (lemma, preposition, case) in [
            ("работать", "с", Case::Instrumental),
            ("лежать", "в", Case::Prepositional),
            ("находиться", "в", Case::Prepositional),
        ] {
            assert!(registry.prepositional_entries_for_lemma(lemma).iter().any(|entry| {
                entry.preposition.as_deref() == Some(preposition)
                    && entry.allowed_cases == [case].into_iter().collect()
            }), "missing {lemma} {preposition} {case:?}");
        }
    }

    #[test]
    fn technical_static_location_frames_disambiguate_v_i_na() {
        let registry = VerbGovernmentRegistry::russian_seed();
        for (lemma, preposition) in [
            ("работать", "в"),
            ("работать", "на"),
            ("лежать", "на"),
            ("находиться", "на"),
            ("запускаться", "в"),
            ("запускаться", "на"),
        ] {
            assert!(registry.prepositional_entries_for_lemma(lemma).iter().any(|entry| {
                entry.preposition.as_deref() == Some(preposition)
                    && entry.allowed_cases == [Case::Prepositional].into_iter().collect()
            }), "missing static location frame {lemma} {preposition}");
        }
    }
