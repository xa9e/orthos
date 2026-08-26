    #[test]
    fn negation_spacing_model_uses_verbal_analyses_conservatively() {
        let lexicon = MorphLexicon::parse_tsv(
            "знаю\tзнать\tVERB\tnumber=sing|person=1|tense=pres|verb_form=finite\n\
             ненавидит\tненавидеть\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite\n",
        );
        let suggestion = split_negated_verb_candidate("незнаю", &lexicon)
            .expect("не + known verb should be split");
        assert_eq!(suggestion.replacement, "не знаю");
        assert!(split_negated_verb_candidate("ненавидит", &lexicon).is_none());
        assert!(split_negated_verb_candidate("неведомо", &lexicon).is_none());
        let (suggestion, analyses) =
            split_negated_verb_candidate_with_analyses("незнаю", |surface| {
                lexicon.analyze(surface)
            })
            .expect("analysis-preserving negation recovery");
        assert_eq!(suggestion.lexical_base, "знаю");
        assert!(analyses.iter().all(|analysis| analysis.pos == PartOfSpeech::Verb));

        let richer = MorphLexicon::parse_tsv(
            "применёнными	применить	PRTF	number=plur|case=ins|adj_form=full\n\
             неприменёнными	неприменённый	ADJ	number=plur|case=ins|adj_form=full\n\
             решённой	решить	PRTF	gender=fem|number=sing|case=gen|adj_form=full\n\
             нерешённой	нерешённый	ADJ	gender=fem|number=sing|case=gen|adj_form=full\n",
        );
        assert!(split_negated_verb_candidate("неприменёнными", &richer).is_none());
        assert!(split_negated_verb_candidate("нерешённой", &richer).is_none());
    }


    #[test]
    fn adjective_government_constructor_enforces_nonempty_complement_shape() {
        assert!(AdjectiveGovernment::new("рад", []).is_none());
        assert!(
            AdjectiveGovernment::new_prepositional("уверенный", "", [Case::Prepositional])
                .is_none()
        );
        let frame = AdjectiveGovernment::new_prepositional(
            "уверенный",
            "в",
            [Case::Prepositional],
        )
        .expect("valid prepositional frame");
        assert_eq!(
            frame.complement_kind(),
            AdjectiveGovernmentComplementKind::PrepositionalObject
        );
        assert_eq!(frame.preposition(), Some("в"));
    }

    #[test]
    fn adjective_government_seed_rejects_correlated_kind_preposition_errors() {
        let direct_with_preposition =
            "рад\tdirect_object\tв\tdat\tproject.seed\tnote\n";
        assert!(AdjectiveGovernmentRegistry::parse_seed_tsv(direct_with_preposition).is_err());

        let prepositional_without_preposition =
            "уверенный\tprepositional_object\t\tprep\tproject.seed\tnote\n";
        assert!(
            AdjectiveGovernmentRegistry::parse_seed_tsv(prepositional_without_preposition).is_err()
        );
    }

    #[test]
    fn adjective_government_seed_registry_is_typed_and_validated() {
        let registry = AdjectiveGovernmentRegistry::russian_seed();
        assert_eq!(registry.len(), 32);
        let entries = registry.lookup("равноценный");
        assert_eq!(entries.len(), 1);
        assert!(entries[0].allows_case(Case::Dative));
        assert!(!entries[0].allows_case(Case::Accusative));
        let confident = registry.lookup("уверенный");
        assert_eq!(confident.len(), 1);
        assert_eq!(
            confident[0].complement_kind(),
            AdjectiveGovernmentComplementKind::PrepositionalObject
        );
        assert_eq!(confident[0].preposition(), Some("в"));
        assert!(confident[0].allows_case(Case::Prepositional));
        let ready = registry.lookup("готовый");
        assert_eq!(ready.len(), 1);
        assert_eq!(
            ready[0].complement_kind(),
            AdjectiveGovernmentComplementKind::PrepositionalObject
        );
        assert_eq!(ready[0].preposition(), Some("к"));
        assert!(ready[0].allows_case(Case::Dative));
        let compatible = registry.lookup("совместимый");
        assert_eq!(compatible.len(), 1);
        assert_eq!(compatible[0].preposition(), Some("с"));
        assert!(compatible[0].allows_case(Case::Instrumental));
        assert_eq!(
            compatible[0].source_id().map(SourceId::as_str),
            Some("project.adjective_government_expanded_seed")
        );
        let necessary = registry.lookup("необходимый");
        assert_eq!(necessary.len(), 2);
        assert!(necessary.iter().any(|entry| {
            entry.complement_kind() == AdjectiveGovernmentComplementKind::DirectObject
                && entry.allows_case(Case::Dative)
        }));
        assert!(necessary.iter().any(|entry| {
            entry.complement_kind() == AdjectiveGovernmentComplementKind::PrepositionalObject
                && entry.preposition() == Some("для")
                && entry.allows_case(Case::Genitive)
        }));
        assert!(registry.lookup("согласный").is_empty());
        assert!(registry.lookup("похожий").is_empty());

        let error = AdjectiveGovernmentRegistry::parse_seed_tsv(
            "равноценный\tdirect_object\t\tweird\tproject.test\tnote\n",
        )
        .unwrap_err();
        assert!(error.message.contains("unknown case"));
    }

    #[test]
    fn adjective_government_distinguishes_complements_from_modifiers() {
        let lexicon = MorphLexicon::parse_tsv(
            "равноценные\tравноценный\tADJF\tnumber=plur|case=nom|adj_form=full\n\
             истребителям\tистребитель\tNOUN\tgender=masc|number=plur|case=dat|animacy=inan\n\
             истребители\tистребитель\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n",
        );
        assert!(adjective_government_allows_nominal_complement(
            &lexicon.analyze("равноценные"),
            &lexicon.analyze("истребителям")
        ));
        assert!(!adjective_government_allows_nominal_complement(
            &lexicon.analyze("равноценные"),
            &lexicon.analyze("истребители")
        ));
    }

    #[test]
    fn distributive_period_seed_is_exact_and_typed() {
        let registry = DistributivePeriodRegistry::russian_seed();
        assert_eq!(registry.len(), 1);
        assert!(registry.lookup("каждый", "полгода").is_some());
        assert!(registry.lookup("каждый", "событие").is_none());

        let error = DistributivePeriodRegistry::parse_seed_tsv(
            "каждый\tполгода\tproject.test\tnote\n\
             каждый\tполгода\tproject.test\tnote\n",
        )
        .unwrap_err();
        assert!(error.message.contains("duplicate"));
    }

    #[test]
    fn distributive_period_requires_proven_morphological_shape() {
        let lexicon = MorphLexicon::parse_tsv(
            "каждые\tкаждый\tADJF\tnumber=plur|case=nom|adj_form=full|Apro\n\
             каждое\tкаждый\tADJF\tgender=neut|number=sing|case=nom|adj_form=full|Apro\n\
             полгода\tполгода\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n\
             события\tсобытие\tNOUN\tgender=neut|number=plur|case=nom|animacy=inan\n\
             событие\tсобытие\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n",
        );
        assert!(distributive_period_allows_number_mismatch(
            &lexicon.analyze("каждые"),
            &lexicon.analyze("полгода")
        ));
        assert!(!distributive_period_allows_number_mismatch(
            &lexicon.analyze("каждое"),
            &lexicon.analyze("полгода")
        ));
        assert!(!distributive_period_allows_number_mismatch(
            &lexicon.analyze("каждые"),
            &lexicon.analyze("событие")
        ));
        assert!(!distributive_period_allows_number_mismatch(
            &lexicon.analyze("каждые"),
            &lexicon.analyze("события")
        ));
    }

    #[test]
    fn partitive_quantifier_seed_is_exact_and_typed() {
        let registry = PartitiveQuantifierRegistry::russian_seed();
        assert_eq!(registry.len(), 1);
        assert!(registry.lookup("большинство").is_some());
        assert!(registry.lookup("событие").is_none());

        let error = PartitiveQuantifierRegistry::parse_seed_tsv(
            "большинство\tproject.test\tnote\n\
             большинство\tproject.test\tnote\n",
        )
        .unwrap_err();
        assert!(error.message.contains("duplicate"));
    }

    #[test]
    fn partitive_quantifier_requires_genitive_plural_dependent() {
        let lexicon = MorphLexicon::parse_tsv(
            "таких\tтакой\tADJF\tnumber=plur|case=gen|adj_form=full|Apro\n\
             такие\tтакой\tADJF\tnumber=plur|case=nom|adj_form=full|Apro\n\
             большинство\tбольшинство\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n\
             событие\tсобытие\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n",
        );
        assert!(partitive_quantifier_allows_preposed_dependent(
            &lexicon.analyze("таких"),
            &lexicon.analyze("большинство")
        ));
        assert!(!partitive_quantifier_allows_preposed_dependent(
            &lexicon.analyze("такие"),
            &lexicon.analyze("большинство")
        ));
        assert!(!partitive_quantifier_allows_preposed_dependent(
            &lexicon.analyze("таких"),
            &lexicon.analyze("событие")
        ));
    }
