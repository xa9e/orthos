use orthos::{CheckOptions, Checker, Corpus, DebugOptions, MorphLexicon, Profile};
use pretty_assertions::assert_eq;
use std::path::PathBuf;

fn checker() -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "маша\tмаша\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
         петя\tпетя\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
         и\tи\tCONJ\tindecl\n\
         пришли\tприйти\tVERB\tnumber=plur|tense=past|mood=ind|verb_form=finite|aspect=perf\n",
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
fn debug_exposes_coordinated_subject_clause_core_provenance() {
    let text = "Маша и Петя пришли.";
    let result = checker().check_with_options(text, &options()).unwrap();
    let debug = result.debug.as_ref().expect("debug report");
    assert_eq!(debug.schema_version, 20);
    let fact_store = debug
        .analysis
        .fact_store
        .as_ref()
        .expect("fact store snapshot");
    let core = fact_store
        .clause_cores
        .iter()
        .find(|core| core.source == "CoordinatedSubjectPredicateAgreement")
        .expect("coordinated clause core debug entry");

    assert_eq!(core.subject, "Маша");
    assert_eq!(core.predicate, "пришли");
    assert_eq!(core.subject_position, "Preposed");
    assert_eq!(core.subject_span.start, 0);
    assert_eq!(core.subject_span.end, "Маша и Петя".len());
    assert_eq!(core.coordination_group_id, Some(0));
    assert!(core.actionable);
}
