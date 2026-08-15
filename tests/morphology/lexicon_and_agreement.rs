#[test]
fn typed_lexicon_preserves_demo_tsv_path() {
    let lexicon = MorphLexicon::demo();
    let analyses = lexicon.analyze("КРАСИВЫЙ");

    assert_eq!(analyses.len(), 2);
    assert!(analyses.iter().all(|analysis| analysis.pos == PartOfSpeech::Adjective));
    assert!(analyses.iter().all(|analysis| analysis.features.number == Some(Number::Singular)));
    assert!(analyses.iter().all(|analysis| analysis.features.gender == Some(Gender::Masculine)));
    assert!(analyses.iter().any(|analysis| analysis.features.case == Some(Case::Nominative)));
    assert!(analyses.iter().any(|analysis| analysis.features.case == Some(Case::Accusative)));
}

#[test]
fn compact_cache_can_load_requested_forms_only() {
    let lexicon = lexicon(
        "дом\tдом\tNOUN\tgender=masc|number=sing|case=nom\n\
         машина\tмашина\tNOUN\tgender=fem|number=sing|case=nom\n",
    );
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock after unix epoch")
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-filtered-cache-{}-{nanos}.bincache",
        std::process::id()
    ));
    lexicon.save_cache(&path).expect("cache writes");
    let mut index_os = path.as_os_str().to_os_string();
    index_os.push(".idx");
    let index_path = PathBuf::from(index_os);
    let mut lemma_index_os = path.as_os_str().to_os_string();
    lemma_index_os.push(".lidx");
    let lemma_index_path = PathBuf::from(lemma_index_os);

    let forms = ["дом".to_owned()].into_iter().collect();
    let filtered = MorphLexicon::load_cache_for_forms(&path, &forms).expect("filtered cache loads");
    let filtered_again =
        MorphLexicon::load_cache_for_forms(&path, &forms).expect("indexed filtered cache loads");
    let index_magic = fs::read(&index_path).expect("index reads");
    let lemma_index_magic = fs::read(&lemma_index_path).expect("lemma index reads");

    assert!(index_path.exists());
    assert!(lemma_index_path.exists());
    assert_eq!(&index_magic[..4], b"RLI3");
    assert_eq!(&lemma_index_magic[..4], b"RLL1");
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered_again.len(), 1);
    assert_eq!(filtered.analyze("дом").len(), 1);
    assert!(filtered.analyze("машина").is_empty());
    assert_eq!(filtered.metadata()[0].entry_count, Some(1));

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&index_path);
    let _ = fs::remove_file(&lemma_index_path);
}

#[test]
fn filtered_cache_loads_only_requested_lemma_paradigm() {
    let lexicon = lexicon(
        "приказа\tприказ\tNOUN\tgender=masc|number=sing|case=gen\tlemma:prikaz\tparadigm:1\n\
         приказу\tприказ\tNOUN\tgender=masc|number=sing|case=dat\tlemma:prikaz\tparadigm:1\n\
         машина\tмашина\tNOUN\tgender=fem|number=sing|case=nom\tlemma:mashina\tparadigm:2\n",
    );
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock after unix epoch")
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-paradigm-cache-{}-{nanos}.bincache",
        std::process::id()
    ));
    lexicon.save_cache(&path).expect("cache writes");

    let forms = ["приказа".to_owned()].into_iter().collect();
    let filtered = MorphLexicon::load_cache_for_forms(&path, &forms)
        .expect("filtered paradigm cache loads");

    assert_eq!(filtered.analyze("приказа").len(), 1);
    assert_eq!(filtered.analyze("приказу").len(), 1);
    assert!(filtered.analyze("машина").is_empty());
    assert_eq!(filtered.len(), 2);

    let mut index_os = path.as_os_str().to_os_string();
    index_os.push(".idx");
    let mut lemma_index_os = path.as_os_str().to_os_string();
    lemma_index_os.push(".lidx");
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(PathBuf::from(index_os));
    let _ = fs::remove_file(PathBuf::from(lemma_index_os));
}

#[test]
fn filtered_cache_supports_verified_subject_predicate_replacement() {
    let lexicon = lexicon(
        "девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom\tlemma:girl\tparadigm:girl\n\
         пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past\tlemma:come\tparadigm:come\n\
         пришла\tприйти\tVERB\tgender=fem|number=sing|tense=past\tlemma:come\tparadigm:come\n",
    );
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock after unix epoch")
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-replacement-cache-{}-{nanos}.bincache",
        std::process::id()
    ));
    lexicon.save_cache(&path).expect("cache writes");

    let forms = ["девочка".to_owned(), "пришёл".to_owned()]
        .into_iter()
        .collect();
    let filtered = MorphLexicon::load_cache_for_forms(&path, &forms)
        .expect("filtered replacement cache loads");
    let checker = Checker::with_morph_lexicon(corpus(), filtered);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = orthos::Profile::Strict;
    let issue = checker
        .check_with_options("Девочка пришёл.", &options)
        .expect("check succeeds")
        .into_issues()
        .into_iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .expect("agreement issue emitted");

    assert_eq!(issue.replacement.as_deref(), Some("Девочка пришла"));

    let mut index_os = path.as_os_str().to_os_string();
    index_os.push(".idx");
    let mut lemma_index_os = path.as_os_str().to_os_string();
    lemma_index_os.push(".lidx");
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(PathBuf::from(index_os));
    let _ = fs::remove_file(PathBuf::from(lemma_index_os));
}
