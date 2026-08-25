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
        assert!(!analyses.is_empty(), "ё token still reaches е-spelled dictionary entry");
        assert!(analyses.iter().all(|analysis| analysis.lemma == "весь"));
        let cases = analyses
            .iter()
            .filter_map(|analysis| analysis.features.case)
            .collect::<BTreeSet<_>>();
        assert_eq!(
            cases,
            [Case::Nominative, Case::Accusative].into_iter().collect(),
            "case syncretism may expand the same folded dictionary reading"
        );
    }

    #[test]
    fn taki_hyphen_model_uses_pos_and_keeps_nominal_taki_separate() {
        let lexicon = MorphLexicon::demo();
        assert_eq!(
            RussianCliticModel::suggest_taki_hyphen("пришёл", "таки", &lexicon).as_deref(),
            Some("пришёл-таки")
        );
        assert_eq!(
            RussianCliticModel::suggest_taki_hyphen("всё", "таки", &lexicon).as_deref(),
            Some("всё-таки")
        );
        assert_eq!(RussianCliticModel::suggest_taki_hyphen("он", "таки", &lexicon), None);
        assert_eq!(RussianCliticModel::suggest_taki_hyphen("сервер", "таки", &lexicon), None);
    }

    #[test]
    fn postpositive_de_model_requires_particle_and_nonproper_known_host() {
        let lexicon = MorphLexicon::parse_tsv(
            "он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
             шарль\tшарль\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Name\n\
             де\tде\tPRCL\tindecl\n",
        );
        assert_eq!(
            RussianCliticModel::suggest_postpositive_de_hyphen("он", "де", &lexicon).as_deref(),
            Some("он-де")
        );
        assert_eq!(
            RussianCliticModel::suggest_postpositive_de_hyphen("Шарль", "де", &lexicon),
            None
        );
        assert_eq!(
            RussianCliticModel::suggest_postpositive_de_hyphen("неизвестныйхост", "де", &lexicon),
            None
        );
    }
