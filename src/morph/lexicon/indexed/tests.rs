use super::*;
use std::time::SystemTime;

// Compact fixtures exercise the storage contract, not language accuracy.
struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("orthos-indexed-{}-{nonce}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let path = root.join("test.bincache");
        let lexicon = MorphLexicon::parse_tsv(concat!(
            "колёса\tколесо\tNOUN\tgender=neut|number=plur|case=nom\n",
            "колеса\tколесо\tNOUN\tgender=neut|number=sing|case=gen\n",
            "ёлка\tёлка\tNOUN\tgender=fem|number=sing|case=nom\n",
            "елка\tелка\tNOUN\tgender=fem|number=sing|case=nom\n",
            "колу\tкол\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n",
            "обновляться\tобновляться\tVERB\tINFN|imperf\n",
            "ответ\tответ\tNOUN\tcase=nom|number=sing|gender=masc\n",
            "сервер\tсервер\tNOUN\tcase=nom|number=sing|gender=masc\n",
            "ответа\tответ\tNOUN\tcase=gen|number=sing|gender=masc\n",
            "светлый\tсветлый\tADJ\tgender=masc|number=sing|case=nom|form=full\n",
        ));
        lexicon.save_cache(&path).unwrap();
        MorphLexicon::ensure_cache_indexes(&path).unwrap();
        Self(path)
    }

    fn open(&self, supplement: bool, limit: usize) -> IndexedMorphAnalyzer {
        IndexedMorphAnalyzer::open(&self.0, supplement, limit).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.0.parent().unwrap());
    }
}

#[test]
fn indexed_spellings_lemmas_and_metadata_match_a_complete_in_memory_load() {
    let fixture = Fixture::new();
    for supplement in [false, true] {
        let mut complete = MorphLexicon::load_cache(&fixture.0).unwrap();
        if supplement {
            complete = complete.with_curated_project_supplement();
        }
        let indexed = fixture.open(supplement, 64);
        assert_eq!(indexed.metadata(), complete.metadata());
        assert_eq!(indexed.capabilities(), complete.capabilities().clone());
        assert!(!indexed.analyze("JSON-ответ").is_empty());
        assert_eq!(indexed.analyze("Колёса").len(), 1);
        assert_eq!(indexed.analyze("Колеса").len(), 2);
        for token in [
            "КОЛЕСА",
            "Колёса",
            "колеса",
            "ЕЛКА",
            "ёлка",
            "Елка",
            "колу",
            "обновлятся",
            "обновляться",
            "Светлый",
            "API-ответ",
            "S3-ответа",
        ] {
            assert_eq!(indexed.analyze(token), complete.analyze(token), "{token}");
        }
        for lemma in [
            "колесо",
            "кол",
            "кола",
            "светлый",
            "ёлка",
            "елка",
            "ответ",
            "JSON-ответ",
        ] {
            assert_eq!(
                indexed.analyses_for_lemma(lemma),
                complete.analyses_for_lemma(lemma),
                "{lemma}"
            );
        }
        indexed.check_health().unwrap();
        assert_eq!(indexed.metadata(), complete.metadata());
    }
}

#[test]
fn zero_or_tiny_budgets_change_retention_not_results_and_never_store_unknown_text() {
    let fixture = Fixture::new();
    for limit in [0, 1, 2, 3] {
        let indexed = fixture.open(false, limit);
        for _ in 0..3 {
            assert_eq!(indexed.analyze("ответ").len(), 1);
            assert_eq!(indexed.analyses_for_lemma("ответ").len(), 2);
            assert_eq!(indexed.analyze("колёса").len(), 1);
            assert_eq!(indexed.analyze("колеса").len(), 2);
            assert!(indexed.analyze("PrivateMarker").is_empty());
            assert!(indexed.analyses_for_lemma("PrivateMarker").is_empty());
            let reader = indexed.reader.lock().unwrap();
            assert!(reader.used <= limit);
            assert_eq!(
                reader.used,
                reader.fifo.iter().map(|(_, weight)| *weight).sum::<usize>()
            );
            assert_eq!(reader.hits.len(), reader.fifo.len());
            assert!(
                !reader
                    .hits
                    .contains_key(&Query::Form("privatemarker".into()))
            );
            assert!(
                !reader
                    .hits
                    .contains_key(&Query::Lemma("PrivateMarker".into()))
            );
            if limit == 0 {
                assert!(reader.hits.is_empty());
            }
        }
        indexed.check_health().unwrap();
    }
}

#[test]
fn opening_requires_current_complete_directories_and_does_not_rebuild_them() {
    let fixture = Fixture::new();
    let index = cache_index_path(&fixture.0);
    let mut file = fs::OpenOptions::new().write(true).open(&index).unwrap();
    file.seek(SeekFrom::Start(4)).unwrap();
    file.write_all(&0u64.to_le_bytes()).unwrap();
    let error = IndexedMorphAnalyzer::open(&fixture.0, false, 10).unwrap_err();
    assert!(error.to_string().contains("stale morphology index"));
    file.set_len(28).unwrap();
    assert!(IndexedMorphAnalyzer::open(&fixture.0, false, 10).is_err());
    assert_eq!(fs::metadata(index).unwrap().len(), 28);
}

#[test]
fn missing_lemma_payload_is_not_consulted_for_simple_form_lookups() {
    let fixture = Fixture::new();
    let indexed = fixture.open(false, 4);
    let index = cache_lemma_index_path(&fixture.0);
    fs::OpenOptions::new()
        .write(true)
        .open(index)
        .unwrap()
        .set_len(0)
        .unwrap();
    assert_eq!(indexed.analyze("ответа").len(), 1);
    indexed.check_health().unwrap();
    assert!(indexed.analyses_for_lemma("ответ").is_empty());
    let error = indexed.check_health().unwrap_err();
    assert!(
        error
            .to_string()
            .contains("indexed morphology lookup failed")
    );
}

#[test]
fn failed_candidate_reads_abort_the_whole_check_instead_of_silently_missing_errors() {
    let fixture = Fixture::new();
    let index = cache_index_path(&fixture.0);
    let mut options = crate::CheckOptions::default();
    options.rule_filter.profile = crate::Profile::Chat;
    let healthy = crate::Checker::with_morph_analyzer(
        crate::Corpus::load_embedded().unwrap(),
        fixture.open(false, 4),
    );
    assert!(
        healthy
            .check_with_options("сервр", &options)
            .unwrap()
            .checked_issues()
            .as_slice()
            .iter()
            .any(|issue| issue.replacement.as_deref() == Some("сервер"))
    );
    let indexed = fixture.open(false, 4);
    fs::OpenOptions::new()
        .write(true)
        .open(index)
        .unwrap()
        .set_len(0)
        .unwrap();
    let checker =
        crate::Checker::with_morph_analyzer(crate::Corpus::load_embedded().unwrap(), indexed);
    // The typo is not indexed; only the curated candidate requires a payload read.
    // The error is latched across a parallel/serial boundary.
    for (input, strategy) in [
        ("сервр", crate::ExecutionStrategy::DeterministicParallel),
        ("PrivateMarker", crate::ExecutionStrategy::Serial),
    ] {
        options.execution_strategy = strategy;
        let error = checker
            .check_with_options(input, &options)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("indexed morphology lookup failed"),
            "{error}"
        );
        assert!(!error.contains(input));
    }
}

#[test]
fn production_scale_requires_opencorpora_and_both_size_floors() {
    let fixture = Fixture::new();
    let mut tiny = MorphLexicon::load_cache(&fixture.0).unwrap();
    // A borrowed metadata record cannot make a tiny fixture production size.
    tiny.metadata[0].source_id = SourceId::new("opencorpora");
    tiny.metadata[0].entry_count = Some(5_100_126);
    assert!(!tiny.has_large_opencorpora());
    tiny.save_cache(&fixture.0).unwrap();
    MorphLexicon::ensure_cache_indexes(&fixture.0).unwrap();
    assert!(!fixture.open(true, 4).has_large_opencorpora());

    assert!(!large_opencorpora_vocabulary(2_999_999, tiny.metadata()));
    assert!(large_opencorpora_vocabulary(3_039_977, tiny.metadata()));
    tiny.metadata[0].entry_count = Some(4_999_999);
    assert!(!large_opencorpora_vocabulary(3_039_977, tiny.metadata()));
    tiny.metadata[0].entry_count = Some(5_100_126);
    tiny.metadata[0].source_id = SourceId::new("other");
    assert!(!large_opencorpora_vocabulary(3_039_977, tiny.metadata()));
}

#[test]
fn full_release_if_requested_has_real_candidates_under_eviction() {
    let Some(path) = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE") else {
        return;
    };
    for limit in [0, 1, 64] {
        let indexed = IndexedMorphAnalyzer::open(&path, false, limit).unwrap();
        assert!(indexed.has_large_opencorpora());
        for lemma in ["демократия", "словарь", "ответ", "абстрактный"]
        {
            assert!(
                indexed.analyze(lemma).iter().any(|a| {
                    a.source_id
                        .as_ref()
                        .is_some_and(|id| id.as_str() == "opencorpora")
                }),
                "{lemma}"
            );
            let paradigm = indexed.analyses_for_lemma(lemma);
            assert!(paradigm.len() > 1, "{lemma}");
            assert!(paradigm.iter().all(|a| a.lemma == lemma));
            assert!(indexed.reader.lock().unwrap().used <= limit);
        }
        assert!(indexed.analyze("демократтия").is_empty());
        assert!(!indexed.analyze("демократия").is_empty());
        assert!(indexed.has_large_opencorpora());
        indexed.check_health().unwrap();
    }
}
