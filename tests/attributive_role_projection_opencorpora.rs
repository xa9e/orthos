use orthos::syntax::{LinguisticFactStore, MorphosyntacticRelationKind};
use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
use std::collections::BTreeSet;
use std::path::PathBuf;

const RULE: &str = "ru.grammar.nominal_group_modifier_agreement_basic";

fn morph_for(forms: &[&str]) -> MorphLexicon {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let forms = forms
        .iter()
        .map(|value| (*value).to_owned())
        .collect::<BTreeSet<_>>();
    MorphLexicon::load_cache_for_forms(root.join("data/lexicon/opencorpora.bincache"), &forms)
        .expect("OpenCorpora cache loads")
}

fn checker_for(forms: &[&str]) -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    Checker::with_morph_lexicon(corpus, morph_for(forms))
}

fn strict_options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

fn has_issue(checker: &Checker, text: &str) -> bool {
    checker
        .check_with_options(text, &strict_options())
        .expect("checker succeeds")
        .issues()
        .iter()
        .any(|issue| issue.rule_id == RULE)
}

#[test]
fn proven_modifier_projects_noun_head_over_finite_verb_homonym() {
    let checker = checker_for(&["удивительному", "удивительное", "дело"]);
    assert!(has_issue(&checker, "Удивительному дело."));
    assert!(!has_issue(&checker, "Удивительное дело."));
}

#[test]
fn ordinary_adjective_reading_is_not_hidden_by_participle_homonym() {
    let checker = checker_for(&["возвышенными", "возвышенные", "речи"]);
    assert!(has_issue(&checker, "Возвышенными речи."));
    assert!(!has_issue(&checker, "Возвышенные речи."));
}

#[test]
fn substantivized_modifier_does_not_force_noun_head_projection() {
    let checker = checker_for(&["этот", "дело", "сделал"]);
    assert!(!has_issue(&checker, "Этот дело сделал."));
}

#[test]
fn direct_case_substantive_homonym_does_not_force_modifier_role() {
    let checker = checker_for(&["старшего", "констебль", "доверял"]);
    assert!(!has_issue(&checker, "Старшего констебль доверял."));
}

#[test]
fn postposed_subject_case_constrains_modifier_case() {
    let forms = ["использовались", "старых", "старые", "методы"];
    let morph = morph_for(&forms);
    let facts = LinguisticFactStore::new("Использовались старых методы.", &morph);
    let subject = facts
        .morphosyntax()
        .relations_by_kind(MorphosyntacticRelationKind::SubjectPredicateAgreement)
        .collect::<Vec<_>>();
    let attributive = facts
        .morphosyntax()
        .relations_by_kind(MorphosyntacticRelationKind::AttributiveAgreement)
        .collect::<Vec<_>>();
    assert!(
        !subject.is_empty() && !attributive.is_empty(),
        "subject={subject:#?} attributive={attributive:#?}"
    );
    let checker = checker_for(&forms);
    assert!(has_issue(&checker, "Использовались старых методы."));
    assert!(!has_issue(&checker, "Использовались старые методы."));

    let transitive = checker_for(&["встретили", "старых", "работников"]);
    assert!(!has_issue(&transitive, "Встретили старых работников."));
}
