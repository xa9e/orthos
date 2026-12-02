    #[test]
    fn semantic_gender_seed_is_strict_and_marks_only_animate_role_nouns() {
        let seed = parse_semantic_gender_flexible_subjects(include_str!(
            "../../../data/grammar/semantic_gender_flexible_subjects.seed.tsv"
        ))
        .expect("built-in seed parses");
        assert!(seed.contains("врач"));
        assert!(seed.contains("директор"));
        assert!(seed.contains("госсекретарь"));
        assert!(parse_semantic_gender_flexible_subjects("врач\trole\nврач\trole\n").is_err());

        let lexicon = MorphLexicon::parse_tsv(
            "врач\tврач\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             мальчик\tмальчик\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             убийца\tубийца\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim|Ms-f\n\
             врач\tврач\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let doctor = lexicon
            .analyze("врач")
            .into_iter()
            .find(|analysis| analysis.features.animacy == Some(Animacy::Animate))
            .expect("animate doctor analysis");
        let inanimate_doctor = lexicon
            .analyze("врач")
            .into_iter()
            .find(|analysis| analysis.features.animacy == Some(Animacy::Inanimate))
            .expect("inanimate fixture analysis");
        let boy = first(&lexicon, "мальчик");
        let killer = first(&lexicon, "убийца");

        assert!(subject_allows_feminine_semantic_agreement(&doctor));
        assert!(subject_allows_semantic_gender_agreement(
            &killer,
            Gender::Masculine
        ));
        assert!(subject_allows_semantic_gender_agreement(
            &killer,
            Gender::Feminine
        ));
        assert!(!subject_allows_feminine_semantic_agreement(&inanimate_doctor));
        assert!(!subject_allows_feminine_semantic_agreement(&boy));
    }

    #[test]
    fn rejects_incompatible_complete_adj_noun_pair() {
        let lexicon = MorphLexicon::parse_tsv(
            "красивый\tкрасивый\tADJ\tgender=masc|number=sing|case=nom\n\
             машина\tмашина\tNOUN\tgender=fem|number=sing|case=nom\n",
        );
        assert!(!can_agree_as_adj_noun(
            &first(&lexicon, "красивый"),
            &first(&lexicon, "машина")
        ));
    }

    #[test]
    fn unknown_or_missing_features_are_not_confident_rejections() {
        let lexicon = MorphLexicon::parse_tsv(
            "красивый\tкрасивый\tADJ\tgender=masc|number=sing\n\
             машина\tмашина\tNOUN\tgender=fem|number=sing|case=nom\n",
        );
        let adj = lexicon.analyze("красивый");
        let noun = lexicon.analyze("машина");
        assert!(!confidently_reject_adj_noun_agreement(&adj, &noun));
        assert!(!confidently_reject_adj_noun_agreement(&[], &noun));
    }

    #[test]
    fn ambiguity_is_safe_by_default() {
        let lexicon = MorphLexicon::parse_tsv(
            "новые\tновый\tADJ\tnumber=plur|case=nom\n\
             дома\tдом\tNOUN\tgender=masc|number=sing|case=gen\n\
             дома\tдом\tNOUN\tgender=masc|number=plur|case=nom\n",
        );
        let adj = lexicon.analyze("новые");
        let noun = lexicon.analyze("дома");
        assert!(!confidently_reject_adj_noun_agreement(&adj, &noun));
    }

    #[test]
    fn preposition_government_check_reports_confident_case_conflict() {
        let registry = PrepositionGovernmentRegistry::russian_seed();
        let lexicon = MorphLexicon::parse_tsv(
            "приказа\tприказ\tNOUN\tgender=masc|number=sing|case=gen\n\
             приказу\tприказ\tNOUN\tgender=masc|number=sing|case=dat\n",
        );

        let bad = preposition_government_check(&registry, "согласно", &lexicon.analyze("приказа"));
        let good =
            preposition_government_check(&registry, "согласно", &lexicon.analyze("приказу"));

        assert!(bad.is_confident_rejection());
        assert_eq!(good.compatibility, MorphCompatibility::Compatible);
    }

    #[test]
    fn known_preposition_lookup_reuses_russian_seed_inventory() {
        assert!(is_known_russian_preposition("В"));
        assert!(is_known_russian_preposition("согласно"));
        assert!(!is_known_russian_preposition("дом"));
    }

    #[test]
    fn secondary_cases_inherit_primary_nominal_agreement() {
        assert_eq!(
            case_compatibility(Some(Case::Prepositional), Some(Case::Locative)),
            MorphCompatibility::Compatible
        );
        assert_eq!(
            case_compatibility(Some(Case::Genitive), Some(Case::Partitive)),
            MorphCompatibility::Compatible
        );
        assert_eq!(
            case_compatibility(Some(Case::Dative), Some(Case::Locative)),
            MorphCompatibility::Incompatible
        );

        let lexicon = MorphLexicon::parse_tsv(
            "тренерском\tтренерский\tADJF\tgender=masc|number=sing|case=loct|adj_form=full\n\
             посту\tпост\tNOUN\tgender=masc|number=sing|case=loc2|animacy=inan\n",
        );
        let adjective = first(&lexicon, "тренерском");
        let noun = first(&lexicon, "посту");
        assert!(can_agree_as_adj_noun(&adjective, &noun));
        let unification = adjective_noun_feature_unification(&[adjective], &[noun]);
        assert_eq!(unification.compatibility(), MorphCompatibility::Compatible);
        assert!(unification.steps.iter().any(|step| {
            step.feature == AgreementFeatureKind::Case
                && step.note.as_deref().is_some_and(|note| note.contains("secondary case"))
        }));
    }

    #[test]
    fn secondary_case_government_is_directional() {
        for (primary, secondary) in [(Case::Prepositional, Case::Locative), (Case::Genitive, Case::Partitive)] {
            assert!(government_case_is_allowed(primary, secondary));
            assert!(government_case_is_allowed(primary, primary));
            assert!(government_case_is_allowed(secondary, secondary));
            assert!(!government_case_is_allowed(secondary, primary));
            assert!(!government_case_is_allowed(Case::Dative, secondary));
            assert!(!government_case_is_allowed(primary, Case::Dative));
        }
        let verbs = VerbGovernmentRegistry::russian_seed();
        assert!(verbs.prepositional_entries_for_lemma("лежать").iter().any(|entry| entry.preposition.as_deref() == Some("на") && entry.allows_case(Case::Locative)));
    }

    #[test]
    fn secondary_cases_inherit_primary_preposition_government() {
        let registry = PrepositionGovernmentRegistry::russian_seed();
        let lexicon = MorphLexicon::parse_tsv(
            "виду\tвид\tNOUN\tgender=masc|number=sing|case=loc2\n\
             борту\tборт\tNOUN\tgender=masc|number=sing|case=loc2\n\
             чаю\tчай\tNOUN\tgender=masc|number=sing|case=gen2\n",
        );

        for (preposition, form) in [("в", "виду"), ("на", "борту"), ("до", "чаю")] {
            let check =
                preposition_government_check(&registry, preposition, &lexicon.analyze(form));
            assert_eq!(
                check.compatibility,
                MorphCompatibility::Compatible,
                "{preposition} {form}"
            );
        }
    }

    #[test]
    fn fixed_preposition_complements_are_exact_surface_exceptions() {
        let registry = PrepositionGovernmentRegistry::russian_seed();
        let lexicon = MorphLexicon::parse_tsv(
            "упаду\tупад\tNOUN\tgender=masc|number=sing|case=dat\n\
             тернии\tтерние\tNOUN\tgender=neut|number=sing|case=prep\n\
             рыцари\tрыцарь\tNOUN\tgender=masc|number=plur|case=nom\n\
             рыцаря\tрыцарь\tNOUN\tgender=masc|number=sing|case=gen\n\
             президенты\tпрезидент\tNOUN\tgender=masc|number=plur|case=nom\n\
             прачки\tпрачка\tNOUN\tgender=fem|number=plur|case=nom|animacy=anim\n\
             жёны\tжена\tNOUN\tgender=fem|number=plur|case=nom|animacy=anim\n\
             строк\tстрока\tNOUN\tgender=fem|number=plur|case=gen|animacy=inan\n\
             дочки\tдочка\tNOUN\tgender=fem|number=plur|case=nom|animacy=anim\n\
             лидеры\tлидер\tNOUN\tgender=masc|number=plur|case=nom|animacy=anim\n\
             гости\tгость\tNOUN\tgender=masc|number=plur|case=nom|animacy=anim\n\
             священники\tсвященник\tNOUN\tgender=masc|number=plur|case=nom|animacy=anim\n\
             деды\tдед\tNOUN\tgender=masc|number=plur|case=nom|animacy=anim\n\
             общем\tобщий\tADJF\tgender=neut|number=sing|case=prep|adj_form=full\n",
        );

        for (preposition, form) in [
            ("до", "упаду"),
            ("через", "тернии"),
            ("в", "рыцари"),
            ("в", "президенты"),
            ("в", "прачки"),
            ("в", "жёны"),
            ("между", "строк"),
            ("в", "дочки"),
            ("в", "лидеры"),
            ("в", "гости"),
            ("во", "священники"),
            ("в", "деды"),
            ("в", "общем"),
        ] {
            assert!(registry.allows_fixed_surface(preposition, form));
            let check =
                preposition_government_check(&registry, preposition, &lexicon.analyze(form));
            assert_eq!(
                check.compatibility,
                MorphCompatibility::Compatible,
                "{preposition} {form}"
            );
        }
        assert!(registry.allows_fixed_surface("на", "счёту"));
        let wrong_surface =
            preposition_government_check(&registry, "в", &lexicon.analyze("рыцаря"));
        assert!(wrong_surface.is_confident_rejection());

        assert!(parse_fixed_preposition_complements(
            "в\tрыцари\trole\nв\tрыцари\trole\n"
        )
        .is_err());
    }

    #[test]
    fn full_adjectives_expose_real_accusative_syncretism() {
        let lexicon = MorphLexicon::demo();
        for surface in ["новый", "этот", "новое", "новые", "нового", "новых"] {
            let analyses = lexicon.analyze(surface);
            assert!(
                analyses.iter().any(|analysis| analysis.features.case == Some(Case::Accusative)),
                "missing accusative reading for {surface}: {analyses:?}"
            );
        }
        assert!(lexicon.analyze("новая").iter().all(|analysis| {
            analysis.features.case != Some(Case::Accusative)
        }));
    }

    #[test]
    fn demonstrative_etot_uses_real_inflection_forms() {
        let lexicon = MorphLexicon::demo();
        for (surface, case) in [
            ("этому", Case::Dative),
            ("этим", Case::Instrumental),
            ("этом", Case::Prepositional),
            ("этими", Case::Instrumental),
        ] {
            assert!(lexicon.analyze(surface).iter().any(|analysis| {
                analysis.lemma == "этот" && analysis.features.case == Some(case)
            }));
        }
        for malformed in ["этотому", "этотым", "этотом"] {
            assert!(lexicon.analyze(malformed).is_empty(), "accepted malformed {malformed}");
        }
    }

    #[test]
    fn closed_class_case_syncretism_covers_common_government_phrases() {
        let lexicon = MorphLexicon::demo();
        for (surface, case) in [
            ("один", Case::Accusative),
            ("два", Case::Accusative),
            ("обеих", Case::Prepositional),
            ("себя", Case::Accusative),
            ("другой", Case::Genitive),
        ] {
            assert!(lexicon.analyze(surface).iter().any(|analysis| {
                analysis.features.case == Some(case)
            }), "missing {case:?} reading for {surface}");
        }
    }


    #[test]
    fn full_adjective_oblique_syncretism_covers_real_russian_forms() {
        let lexicon = MorphLexicon::demo();
        for (surface, case, gender) in [
            ("маленьких", Case::Prepositional, None),
            ("каждого", Case::Genitive, Some(Gender::Neuter)),
            ("всего", Case::Genitive, Some(Gender::Neuter)),
            ("другой", Case::Prepositional, Some(Gender::Feminine)),
        ] {
            assert!(lexicon.analyze(surface).iter().any(|analysis| {
                analysis.features.case == Some(case)
                    && gender.is_none_or(|gender| analysis.features.gender == Some(gender))
            }), "missing syncretic reading for {surface}");
        }
    }
