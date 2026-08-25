use orthos::{CheckOptions, Checker, Corpus, DebugOptions, MorphLexicon, Profile};
use pretty_assertions::assert_eq;
use std::path::PathBuf;

fn checker() -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
         проверяет\tпроверять\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
         текст\tтекст\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
         текст\tтекст\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
         правило\tправило\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n\
         правило\tправило\tNOUN\tgender=neut|number=sing|case=acc|animacy=inan\n",
    );
    Checker::with_morph_lexicon(corpus, morph)
}

fn options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options.debug = DebugOptions::enabled();
    options
}

#[test]
fn debug_exposes_actionable_repeated_coordination_series() {
    let result = checker()
        .check_with_options("Он проверяет и текст и правило.", &options())
        .unwrap();
    let debug = result.debug.as_ref().expect("debug report");
    assert_eq!(debug.schema_version, 20);
    let fact_store = debug
        .analysis
        .fact_store
        .as_ref()
        .expect("fact store snapshot");
    let series = fact_store
        .coordination_series
        .first()
        .expect("coordination series debug entry");

    assert_eq!(series.kind, "RepeatedConjunction");
    assert_eq!(series.role, "Nominal");
    assert_eq!(series.context_kind.as_deref(), Some("VerbGovernment"));
    assert_eq!(series.context_head.as_deref(), Some("проверяет"));
    assert_eq!(series.governed_case.as_deref(), Some("Accusative"));
    assert_eq!(series.members, vec!["текст", "правило"]);
    assert_eq!(series.missing_comma_gaps.len(), 1);
    assert!(series.actionable);
    assert!(series.requires_comma);
}
