use orthos::{CheckOptions, Checker, Corpus, DebugOptions, Profile};
use pretty_assertions::assert_eq;
use std::path::PathBuf;

#[test]
fn debug_exposes_stable_introductory_construction_and_missing_comma_state() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let checker = Checker::new(corpus);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options.debug = DebugOptions::enabled();
    let result = checker
        .check_with_options("Как правило сервис работает.", &options)
        .unwrap();
    let debug = result.debug.as_ref().expect("debug report");
    assert_eq!(debug.schema_version, 20);
    let construction = debug
        .analysis
        .fact_store
        .as_ref()
        .expect("fact store snapshot")
        .introductory_constructions
        .first()
        .expect("introductory debug entry");

    assert_eq!(construction.kind, "StableInitialPhrase");
    assert_eq!(construction.canonical, "как правило");
    assert!(construction.comma_span.is_none());
    assert!(construction.actionable);
    assert!(construction.requires_closing_comma);
}
