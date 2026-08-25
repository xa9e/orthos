use orthos::{CheckOptions, Checker, Corpus, DebugOptions, MorphLexicon, Profile};
use pretty_assertions::assert_eq;
use std::path::PathBuf;

#[test]
fn debug_exposes_zero_copula_nominal_core_and_projected_predicate() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let checker = Checker::with_morph_lexicon(corpus, MorphLexicon::demo());
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options.debug = DebugOptions::enabled();
    let result = checker
        .check_with_options("Москва столица России.", &options)
        .unwrap();
    let debug = result.debug.as_ref().expect("debug report");
    assert_eq!(debug.schema_version, 20);
    let store = debug.analysis.fact_store.as_ref().expect("fact store");
    let core = store
        .zero_copula_nominal_cores
        .first()
        .expect("zero-copula debug core");
    assert_eq!(core.subject, "Москва");
    assert_eq!(core.predicate, "столица");
    assert_eq!(core.separator_kind, "MissingDash");
    assert_eq!(core.dash_policy, "Required");
    assert!(core.actionable);
    assert!(core.requires_dash);
    assert!(store.predicate_cores.iter().any(|predicate| {
        predicate.predicate == "столица"
            && predicate.predicate_kind == "Nominal"
            && predicate.source == "ZeroCopulaNominal"
    }));
    assert!(store.clause_cores.iter().any(|clause| {
        clause.subject == "Москва"
            && clause.predicate == "столица"
            && clause.predicate_kind == "Nominal"
            && clause.source == "ZeroCopulaNominal"
    }));
}
