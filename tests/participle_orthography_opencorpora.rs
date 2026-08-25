use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn checker_for(forms: &[&str]) -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let forms = forms
        .iter()
        .map(|value| (*value).to_owned())
        .collect::<BTreeSet<_>>();
    let morph =
        MorphLexicon::load_cache_for_forms(root.join("data/lexicon/opencorpora.bincache"), &forms)
            .expect("OpenCorpora cache loads");
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    Checker::with_morph_lexicon(corpus, morph)
}

fn strict_options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

#[test]
fn opencorpora_short_passive_participle_proves_separate_ne() {
    let checker = checker_for(&["работа", "выполнена", "невыполнена"]);
    let issues = checker
        .check_with_options("Работа невыполнена.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.orthography.ne_short_participle")
        .unwrap_or_else(|| panic!("short participle negation issue expected: {issues:?}"));
    assert_eq!(issue.replacement.as_deref(), Some("не выполнена"));
}

#[test]
fn opencorpora_known_short_adjective_blocks_participle_ne_rule() {
    let checker = checker_for(&["система", "независима", "зависима"]);
    let issues = checker
        .check_with_options("Система независима.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert!(
        issues
            .iter()
            .all(|issue| issue.rule_id != "ru.orthography.ne_short_participle"),
        "known short adjective must suppress participle rule: {issues:?}"
    );
}

#[test]
fn opencorpora_short_passive_participle_proves_single_n_correction() {
    let checker = checker_for(&["работа", "выполнена", "выполненна"]);
    let issues = checker
        .check_with_options("Работа выполненна.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.orthography.short_participle_single_n")
        .unwrap_or_else(|| panic!("short participle н/нн issue expected: {issues:?}"));
    assert_eq!(issue.replacement.as_deref(), Some("выполнена"));
}

#[test]
fn opencorpora_known_short_adjective_with_nn_is_preserved() {
    let checker = checker_for(&["девушка", "воспитанна", "воспитана"]);
    let issues = checker
        .check_with_options("Девушка воспитанна.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert!(
        issues
            .iter()
            .all(|issue| issue.rule_id != "ru.orthography.short_participle_single_n"),
        "known short adjective with нн must be preserved: {issues:?}"
    );
}
