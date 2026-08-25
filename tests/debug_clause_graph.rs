use orthos::{CheckOptions, Checker, Corpus, DebugOptions, MorphLexicon, Profile};
use pretty_assertions::assert_eq;
use std::path::PathBuf;

fn checker_with_morph(tsv: &str) -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    Checker::with_morph_lexicon(corpus, MorphLexicon::parse_tsv(tsv))
}

fn strict_options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

#[test]
fn debug_report_exposes_clause_dependency_graph_resolution() {
    let morph = "он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
                 ушёл\tуйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n\
                 потому\tпотому\tADVB\t\n\
                 что\tчто\tCONJ\t\n\
                 устал\tустать\tVERB\tgender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n";
    let mut options = strict_options();
    options.debug = DebugOptions::enabled();
    let result = checker_with_morph(morph)
        .check_with_options("Он ушёл потому что устал.", &options)
        .unwrap();
    let debug = result.debug.as_ref().expect("debug report");
    assert_eq!(debug.schema_version, 20);
    let fact_store = debug
        .analysis
        .fact_store
        .as_ref()
        .expect("fact store snapshot");
    let link = fact_store
        .clause_dependencies
        .iter()
        .find(|link| link.marker == "потому что")
        .expect("clause dependency debug entry");

    assert_eq!(link.resolution, "Direct");
    assert_eq!(link.order, "ParentBeforeDependent");
    assert_eq!(link.parent_predicate.as_deref(), Some("ушёл"));
    assert_eq!(link.dependent_predicate.as_deref(), Some("устал"));
    assert!(link.actionable);
    assert!(link.proves_subordinate_boundary);
    assert!(link.blockers.is_empty());
}

#[test]
fn debug_report_exposes_clause_junction_correlative_state() {
    let morph = "он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
                 сказал\tсказать\tVERB\ttran|gender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n\
                 будет\tбыть\tVERB\tnumber=sing|person=3|tense=futr|mood=ind|verb_form=finite\n\
                 дождь\tдождь\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
                 останется\tостаться\tVERB\tnumber=sing|person=3|tense=futr|mood=ind|verb_form=finite\n";
    let mut options = strict_options();
    options.debug = DebugOptions::enabled();
    let result = checker_with_morph(morph)
        .check_with_options("Он сказал, что если будет дождь, то останется.", &options)
        .unwrap();
    let fact_store = result
        .debug
        .as_ref()
        .expect("debug report")
        .analysis
        .fact_store
        .as_ref()
        .expect("fact store snapshot");
    let junction = fact_store
        .clause_junctions
        .first()
        .expect("clause junction debug entry");

    assert_eq!(junction.resolution, "TightCorrelative");
    assert_eq!(junction.inner_predicate.as_deref(), Some("будет"));
    assert_eq!(
        junction.continuation_predicate.as_deref(),
        Some("останется")
    );
    assert_eq!(junction.correlative.as_deref(), Some("то"));
    assert!(junction.actionable);
    assert!(!junction.requires_opening_comma);
}

#[test]
fn debug_report_marks_recoverable_negated_predicate_evidence() {
    let morph = "я\tя\tNPRO\tnumber=sing|case=nom|person=1\n\
                 знаю\tзнать\tVERB\tnumber=sing|person=1|tense=pres|mood=ind|verb_form=finite\n";
    let mut options = strict_options();
    options.debug = DebugOptions::enabled();
    let result = checker_with_morph(morph)
        .check_with_options("Я знаю что незнаю ответ.", &options)
        .unwrap();
    let debug = result.debug.as_ref().expect("debug report");
    assert_eq!(debug.schema_version, 20);
    let fact_store = debug
        .analysis
        .fact_store
        .as_ref()
        .expect("fact store snapshot");
    let predicate = fact_store
        .predicate_cores
        .iter()
        .find(|core| core.predicate == "незнаю")
        .expect("recoverable predicate debug entry");

    assert_eq!(predicate.source, "RecoverableNegatedVerb");
    assert_eq!(predicate.normalized_surface.as_deref(), Some("знаю"));
    assert!(predicate.actionable);
    assert!(fact_store.clause_dependencies.iter().any(|link| {
        link.marker == "что"
            && link.boundary_evidence_predicate.as_deref() == Some("незнаю")
            && link.proves_subordinate_boundary
    }));
}
