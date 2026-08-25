use orthos::{CheckOptions, Checker, Corpus, DebugOptions, MorphLexicon, Profile};
use pretty_assertions::assert_eq;
use std::path::PathBuf;

#[test]
fn debug_exposes_relation_backed_prepositional_scope_group() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "новой\tновый\tADJF\tgender=fem|number=sing|case=prep|adj_form=full\n\
         системе\tсистема\tNOUN\tgender=fem|number=sing|case=prep|animacy=inan\n\
         сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
         работает\tработать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n",
    );
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options.debug = DebugOptions::enabled();
    let result = checker
        .check_with_options("В новой системе сервис работает.", &options)
        .unwrap();
    let debug = result.debug.as_ref().expect("debug report");
    assert_eq!(debug.schema_version, 20);
    let scope = debug
        .analysis
        .fact_store
        .as_ref()
        .expect("fact store snapshot")
        .prepositional_scopes
        .iter()
        .find(|scope| scope.preposition == "В" && scope.head == "системе")
        .expect("scope debug entry");

    assert_eq!(scope.modifiers, vec!["новой"]);
    assert_eq!(scope.governed_cases, vec!["Prepositional"]);
    assert!(scope.actionable);
    assert!(scope.blockers.is_empty());
}
