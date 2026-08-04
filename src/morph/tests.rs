#[cfg(test)]
mod tests {
    use super::*;

    fn first(lexicon: &MorphLexicon, token: &str) -> MorphAnalysis {
        lexicon
            .analyze(token)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("missing analysis for {token}"))
    }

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
    fn curated_project_supplement_merge_is_idempotent_and_resets_lemma_index() {
        let mut lexicon = MorphLexicon::parse_tsv(
            "дом\tдом\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let _ = lexicon.analyses_for_lemma("дом");
        assert!(lexicon.lemma_index.get().is_some());
        lexicon.merge(MorphLexicon::curated_project_supplement());
        assert!(lexicon.lemma_index.get().is_none());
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
    fn semantic_gender_seed_is_strict_and_marks_only_animate_role_nouns() {
        let seed = parse_semantic_gender_flexible_subjects(include_str!(
            "../../data/grammar/semantic_gender_flexible_subjects.seed.tsv"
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
    fn clitic_model_suggests_hyphens_for_seed_groups() {
        let indefinite = RussianCliticModel::suggest_missing_hyphen(
            "Кто",
            "то",
            CliticHyphenGroup::IndefinitePronominal,
        )
        .expect("indefinite clitic suggestion");
        assert_eq!(indefinite.replacement, "Кто-то");

        let emphatic = RussianCliticModel::suggest_missing_hyphen(
            "я",
            "то",
            CliticHyphenGroup::EmphaticToPronounSeed,
        )
        .expect("emphatic clitic suggestion");
        assert_eq!(emphatic.replacement, "я-то");
        assert!(RussianCliticModel::suggest_missing_hyphen(
            "дом",
            "то",
            CliticHyphenGroup::EmphaticToPronounSeed,
        )
        .is_none());
    }

    #[test]
    fn yo_less_token_finds_yo_spelled_dictionary_forms() {
        let lexicon = MorphLexicon::parse_tsv(
            "колёса\tколесо\tNOUN\tgender=neut|number=plur|case=nom\n\
             колеса\tколесо\tNOUN\tgender=neut|number=sing|case=gen\n",
        );
        let analyses = lexicon.analyze("Колеса");
        assert_eq!(analyses.len(), 2, "е-spelled token keeps both ё-variants as ambiguity");
        assert!(analyses.iter().any(|a| a.features.number == Some(Number::Plural)));
        assert!(analyses.iter().any(|a| a.features.number == Some(Number::Singular)));
    }

    #[test]
    fn current_cache_serialization_is_deterministic() {
        let first = MorphLexicon::parse_tsv(
            "ёж\tёж\tNOUN\tcase=nom\n\
             арбуз\tарбуз\tNOUN\tcase=nom\n",
        );
        let second = MorphLexicon::parse_tsv(
            "арбуз\tарбуз\tNOUN\tcase=nom\n\
             ёж\tёж\tNOUN\tcase=nom\n",
        );
        let mut first_bytes = Vec::new();
        let mut second_bytes = Vec::new();
        write_compact_cache(
            &first.entries,
            &first.metadata,
            &mut first_bytes,
            Path::new("first.bincache"),
        )
        .unwrap();
        write_compact_cache(
            &second.entries,
            &second.metadata,
            &mut second_bytes,
            Path::new("second.bincache"),
        )
        .unwrap();

        assert_eq!(first_bytes, second_bytes);
        assert_eq!(&first_bytes[..4], b"RLM2");
    }

    #[test]
    fn legacy_rlm1_cache_is_folded_on_full_and_indexed_load() {
        let plural = MorphAnalysis::new(
            "колёса",
            "колесо",
            PartOfSpeech::Noun,
            MorphFeatures::parse("gender=neut|number=plur|case=nom"),
        );
        let singular = MorphAnalysis::new(
            "колеса",
            "колесо",
            PartOfSpeech::Noun,
            MorphFeatures::parse("gender=neut|number=sing|case=gen"),
        );
        let entries = HashMap::from([
            ("колёса".to_owned(), vec![plural]),
            ("колеса".to_owned(), vec![singular]),
        ]);
        let metadata = vec![DictionaryMetadata::curated_project(
            "fixture.rlm1",
            "Legacy RLM1 fixture",
        )];
        let mut bytes = Vec::new();
        write_compact_cache(&entries, &metadata, &mut bytes, Path::new("fixture.bincache"))
            .expect("fixture cache serializes");
        bytes[..4].copy_from_slice(LEGACY_CACHE_MAGIC);

        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock after unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "orthos-legacy-rlm1-{}-{nanos}.bincache",
            std::process::id()
        ));
        fs::write(&path, bytes).expect("fixture cache writes");

        let full = MorphLexicon::load_cache(&path).expect("legacy full cache loads");
        let forms = ["колеса".to_owned()].into_iter().collect();
        let filtered =
            MorphLexicon::load_cache_for_forms(&path, &forms).expect("legacy indexed cache loads");

        for lexicon in [&full, &filtered] {
            assert_eq!(lexicon.len(), 2, "both legacy analyses remain available");
            assert_eq!(lexicon.analyze("колеса").len(), 2);
            assert_eq!(lexicon.analyze("колёса").len(), 1);
            assert_eq!(
                lexicon.analyze("колёса")[0].features.number,
                Some(Number::Plural)
            );
        }

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(cache_index_path(&path));
    }

    #[test]
    fn legacy_rli2_index_is_validated_and_upgraded_without_scanning_cache() {
        let analysis = MorphAnalysis::new(
            "колёса",
            "колесо",
            PartOfSpeech::Noun,
            MorphFeatures::parse("gender=neut|number=plur|case=nom"),
        );
        let entries = HashMap::from([("колёса".to_owned(), vec![analysis])]);
        let metadata = vec![DictionaryMetadata::curated_project(
            "fixture.rli2",
            "Legacy RLI2 fixture",
        )];
        let mut cache_bytes = Vec::new();
        write_compact_cache(
            &entries,
            &metadata,
            &mut cache_bytes,
            Path::new("fixture.bincache"),
        )
        .expect("fixture cache serializes");
        cache_bytes[..4].copy_from_slice(LEGACY_CACHE_MAGIC);

        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock after unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "orthos-legacy-rli2-{}-{nanos}.bincache",
            std::process::id()
        ));
        fs::write(&path, cache_bytes).expect("fixture cache writes");

        let mut cache = std::io::BufReader::new(fs::File::open(&path).expect("cache opens"));
        let mut magic = [0u8; 4];
        cache.read_exact(&mut magic).expect("cache magic reads");
        assert_eq!(&magic, LEGACY_CACHE_MAGIC);
        assert_eq!(read_u32(&mut cache, &path).expect("entry count reads"), 1);
        let entry_offset = cache.stream_position().expect("entry offset reads");
        let _ = read_str(&mut cache, &path).expect("key reads");
        let analysis_count = read_u32(&mut cache, &path).expect("analysis count reads") as usize;
        skip_analysis_records(&mut cache, analysis_count, &path).expect("analysis skips");
        let metadata_offset = cache.stream_position().expect("metadata offset reads");

        let index_path = cache_index_path(&path);
        let legacy_stamp = CacheFileStamp {
            len: fs::metadata(&path).expect("cache stats").len(),
            modified_secs: 0,
            modified_nanos: 0,
        };
        let legacy_entry = CacheIndexEntry {
            key: "колёса".to_owned(),
            hash: stable_cache_key_hash("колёса"),
            cache_offset: entry_offset,
        };
        let mut index_bytes = Vec::new();
        write_cache_index(
            &mut index_bytes,
            &index_path,
            legacy_stamp,
            vec![legacy_entry],
            metadata_offset,
        )
        .expect("legacy index serializes");
        index_bytes[..4].copy_from_slice(LEGACY_CACHE_INDEX_MAGIC);
        fs::write(&index_path, index_bytes).expect("legacy index writes");

        let forms = ["колеса".to_owned()].into_iter().collect();
        let filtered =
            MorphLexicon::load_cache_for_forms(&path, &forms).expect("legacy index upgrades");
        let upgraded = fs::read(&index_path).expect("upgraded index reads");

        assert_eq!(&upgraded[..4], CACHE_INDEX_MAGIC);
        assert_eq!(filtered.analyze("колеса").len(), 1);
        assert_eq!(filtered.analyze("колёса").len(), 1);

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&index_path);
    }

    #[test]
    fn explicit_yo_token_disambiguates_within_folded_bucket() {
        let lexicon = MorphLexicon::parse_tsv(
            "колёса\tколесо\tNOUN\tgender=neut|number=plur|case=nom\topencorpora:1\topencorpora:paradigm:1\topencorpora\n\
             колеса\tколесо\tNOUN\tgender=neut|number=sing|case=gen\topencorpora:1\topencorpora:paradigm:1\topencorpora\n",
        );
        let analyses = lexicon.analyze("колёса");
        assert_eq!(analyses.len(), 1);
        assert_eq!(analyses[0].features.number, Some(Number::Plural));
    }

    #[test]
    fn explicit_yo_token_inherits_secondary_case_from_same_paradigm() {
        let lexicon = MorphLexicon::parse_tsv(
            "счёту\tсчёт\tNOUN\tgender=masc|number=sing|case=dat\topencorpora:2\topencorpora:paradigm:2\topencorpora\n\
             счету\tсчёт\tNOUN\tgender=masc|number=sing|case=loc2\topencorpora:2\topencorpora:paradigm:2\topencorpora\n\
             счету\tсчет\tNOUN\tgender=masc|number=sing|case=gen\topencorpora:3\topencorpora:paradigm:3\topencorpora\n",
        );
        let cases = lexicon
            .analyze("счёту")
            .into_iter()
            .filter_map(|analysis| analysis.features.case)
            .collect::<BTreeSet<_>>();
        assert_eq!(cases, [Case::Dative, Case::Locative].into_iter().collect());
    }

    #[test]
    fn yo_token_without_exact_entry_falls_back_to_folded_bucket() {
        let lexicon = MorphLexicon::parse_tsv(
            "все\tвесь\tADJ\tnumber=plur|case=nom|adj_form=full\n",
        );
        let analyses = lexicon.analyze("всё");
        assert_eq!(analyses.len(), 1, "ё token still reaches е-spelled dictionary entry");
        assert_eq!(analyses[0].lemma, "весь");
    }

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
    }


    #[test]
    fn adjective_government_seed_registry_is_typed_and_validated() {
        let registry = AdjectiveGovernmentRegistry::russian_seed();
        assert_eq!(registry.len(), 1);
        let entries = registry.lookup("равноценный");
        assert_eq!(entries.len(), 1);
        assert!(entries[0].allows_case(Case::Dative));
        assert!(!entries[0].allows_case(Case::Accusative));

        let error = AdjectiveGovernmentRegistry::parse_seed_tsv(
            "равноценный\tweird\tproject.test\tnote\n",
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

}
