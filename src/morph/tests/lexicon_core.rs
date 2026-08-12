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
