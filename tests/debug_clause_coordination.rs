use orthos::{CheckOptions, Checker, Corpus, DebugOptions, MorphLexicon, Profile};
use pretty_assertions::assert_eq;
use std::path::PathBuf;

fn checker() -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
         воркер\tворкер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
         отвечает\tотвечать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
         читает\tчитать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
         утром\tутром\tADV\tdegree=pos\n",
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
fn debug_exposes_independent_clause_coordination() {
    let result = checker()
        .check_with_options("Сервис отвечает и воркер читает.", &options())
        .unwrap();
    let debug = result.debug.as_ref().expect("debug report");
    assert_eq!(debug.schema_version, 20);
    let fact_store = debug
        .analysis
        .fact_store
        .as_ref()
        .expect("fact store snapshot");
    let link = fact_store
        .clause_coordinations
        .first()
        .expect("clause coordination debug entry");

    assert_eq!(link.kind, "IndependentClauses");
    assert_eq!(link.left_subject.as_deref(), Some("Сервис"));
    assert_eq!(link.right_subject.as_deref(), Some("воркер"));
    assert!(link.requires_comma);
    assert!(!link.forbids_comma_due_to_common_element);
}

#[test]
fn debug_exposes_common_initial_element_and_comma_policy() {
    let result = checker()
        .check_with_options("Утром сервис отвечает, и воркер читает.", &options())
        .unwrap();
    let fact_store = result
        .debug
        .as_ref()
        .expect("debug report")
        .analysis
        .fact_store
        .as_ref()
        .expect("fact store snapshot");
    let link = fact_store
        .clause_coordinations
        .first()
        .expect("clause coordination debug entry");

    assert_eq!(link.kind, "CommonInitialElement");
    assert_eq!(link.common_element.as_deref(), Some("Утром"));
    assert_eq!(
        link.common_element_kind.as_deref(),
        Some("InitialAdverbial")
    );
    assert!(link.comma_span.is_some());
    assert!(!link.requires_comma);
    assert!(link.forbids_comma_due_to_common_element);
}

#[test]
fn debug_exposes_dependency_backed_common_subordinate_scope() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "сеть\tсеть\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
         сеть\tсеть\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
         работает\tработать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
         сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
         воркер\tворкер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
         отвечает\tотвечать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
         читает\tчитать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n",
    );
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let result = checker
        .check_with_options(
            "Когда сеть работает, сервис отвечает, и воркер читает.",
            &options(),
        )
        .unwrap();
    let debug = result.debug.as_ref().expect("debug report");
    assert_eq!(debug.schema_version, 20);
    let fact_store = debug
        .analysis
        .fact_store
        .as_ref()
        .expect("fact store snapshot");
    let link = fact_store
        .clause_coordinations
        .first()
        .expect("clause coordination debug entry");

    assert_eq!(link.kind, "CommonInitialElement");
    assert_eq!(
        link.common_element_kind.as_deref(),
        Some("InitialSubordinateClause")
    );
    assert_eq!(link.common_element.as_deref(), Some("Когда сеть работает"));
    assert!(link.common_element_source_dependency.is_some());
    assert!(link.forbids_comma_due_to_common_element);
}
