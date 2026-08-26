use orthos::{
    AdjectiveGovernmentFixtureSet, AdjectiveGovernmentRegistry, CheckOptions, Checker, Corpus,
    DiagnosticProof, DiagnosticProofKind, MorphLexicon, Profile,
};
use pretty_assertions::assert_eq;
use std::path::PathBuf;

fn checker() -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    Checker::new(corpus)
}

fn strict_options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

#[test]
fn grammar_model_rules_return_machine_readable_proofs() {
    let issues = checker()
        .check_with_options("Согласно приказа. Два дом стояли рядом.", &strict_options())
        .unwrap()
        .into_issues();

    let government = issues
        .iter()
        .find(|i| i.rule_id == "ru.grammar.preposition_government_basic")
        .expect("preposition government issue");
    assert_eq!(
        government.proof.as_ref().expect("government proof").kind(),
        DiagnosticProofKind::GovernmentConflict
    );

    let quantity = issues
        .iter()
        .find(|i| i.rule_id == "ru.grammar.numeral_noun_agreement")
        .expect("quantity government issue");
    assert_eq!(
        quantity.proof.as_ref().expect("quantity proof").kind(),
        DiagnosticProofKind::QuantityConflict
    );
}

#[test]
fn preposition_government_rules_split_adjacent_and_group_frames() {
    let adjacent = checker()
        .check_with_options("Согласно приказа, встреча перенесена.", &strict_options())
        .unwrap()
        .into_issues();
    assert!(
        adjacent
            .iter()
            .any(|i| i.rule_id == "ru.grammar.preposition_government_basic")
    );
    assert!(
        !adjacent
            .iter()
            .any(|i| i.rule_id == "ru.grammar.preposition_nominal_group_government_basic")
    );

    let grouped = checker()
        .check_with_options(
            "Согласно новому приказа, встреча перенесена.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    assert!(
        grouped
            .iter()
            .any(|i| i.rule_id == "ru.grammar.preposition_nominal_group_government_basic")
    );
}

#[test]
fn quantity_rules_use_maximal_compound_numeral_frames() {
    let issues = checker()
        .check_with_options(
            "Сто двадцать два новых дом стояли рядом.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();

    let typed = issues
        .iter()
        .find(|i| i.rule_id == "ru.grammar.typed_compound_numeral_nominal_group_agreement_basic")
        .expect("typed quantity issue");
    assert_eq!(
        typed.replacement.as_deref(),
        Some("Сто двадцать два новых дома")
    );
    assert!(
        !issues
            .iter()
            .any(|i| { i.rule_id == "ru.grammar.compound_numeral_nominal_group_agreement_basic" })
    );
}
fn checker_with_morph(tsv: &str) -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(tsv).with_curated_project_supplement();
    Checker::with_morph_lexicon(corpus, morph)
}

fn assert_proof_fact(proof: &DiagnosticProof, key: &str, expected: &str) {
    assert!(
        proof
            .facts()
            .iter()
            .any(|fact| fact.key == key && fact.value == expected),
        "missing proof fact {key}={expected:?}; facts: {:?}",
        proof.facts()
    );
}

include!("model_backed_rules/adjective_government.rs");

include!("model_backed_rules/noun_government.rs");
