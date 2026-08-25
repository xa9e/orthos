use orthos::{CheckOptions, Checker, Corpus, DebugOptions, MorphLexicon, Profile};
use pretty_assertions::assert_eq;
use std::path::PathBuf;

#[test]
fn debug_exposes_refined_nested_clause_hierarchy_and_provenance() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
         сказал\tсказать\tVERB\ttran|gender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n\
         будет\tбыть\tVERB\tnumber=sing|person=3|tense=futr|mood=ind|verb_form=finite\n\
         дождь\tдождь\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
         останется\tостаться\tVERB\tnumber=sing|person=3|tense=futr|mood=ind|verb_form=finite\n",
    );
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options.debug = DebugOptions::enabled();
    let result = checker
        .check_with_options("Он сказал, что если будет дождь, то останется.", &options)
        .unwrap();
    let debug = result.debug.as_ref().expect("debug report");
    assert_eq!(debug.schema_version, 20);
    let store = debug
        .analysis
        .fact_store
        .as_ref()
        .expect("fact store snapshot");

    assert_eq!(store.clause_hierarchy.max_depth, Some(2));
    assert_eq!(store.clause_hierarchy.root_ids.len(), 1);
    let depth = |predicate: &str| {
        store
            .clause_hierarchy
            .nodes
            .iter()
            .find(|node| node.predicate == predicate)
            .and_then(|node| node.depth)
    };
    assert_eq!(depth("сказал"), Some(0));
    assert_eq!(depth("останется"), Some(1));
    assert_eq!(depth("будет"), Some(2));

    let refined = store
        .clause_dependencies
        .iter()
        .filter(|link| link.refinement_junction == Some(0))
        .collect::<Vec<_>>();
    assert_eq!(refined.len(), 2);
    assert_eq!(refined[0].resolution, "NestedContinuation");
    assert_eq!(refined[1].resolution, "NestedInitialDependent");
    assert!(refined.iter().all(|link| link.actionable));
}
