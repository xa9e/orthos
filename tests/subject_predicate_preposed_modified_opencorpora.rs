use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn checker_for(forms: &[&str]) -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let forms = forms
        .iter()
        .map(|value| (*value).to_owned())
        .collect::<BTreeSet<_>>();
    let morph =
        MorphLexicon::load_cache_for_forms(root.join("data/lexicon/opencorpora.bincache"), &forms)
            .expect("OpenCorpora cache loads");
    Checker::with_morph_lexicon(corpus, morph)
}

fn strict_options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

#[test]
fn preposed_modified_subject_can_resolve_nom_acc_head_before_finite_copula() {
    let checker = checker_for(&[
        "некоторые",
        "открытки",
        "была",
        "были",
        "отправлены",
        "эти",
        "письма",
        "отправил",
        "специалист",
    ]);
    let issues = checker
        .check_with_options("Некоторые открытки была отправлены.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| {
            panic!("modified copular subject conflict must be reported: {issues:?}")
        });
    assert_eq!(
        issue.replacement.as_deref(),
        Some("Некоторые открытки были")
    );

    for text in [
        "Некоторые открытки были отправлены.",
        "Эти письма отправил специалист.",
    ] {
        let issues = checker
            .check_with_options(text, &strict_options())
            .expect("checker succeeds")
            .into_issues();
        assert!(
            issues
                .iter()
                .all(|issue| { issue.rule_id != "ru.grammar.subject_predicate_agreement_basic" }),
            "modified-subject projection must stay conservative for {text}: {issues:?}"
        );
    }
}

#[test]
fn preposed_modifier_can_disambiguate_nominative_head_before_noncopula_predicate() {
    let checker = checker_for(&["эта", "дверь", "закрылись", "закрылась"]);
    let issues = checker
        .check_with_options("Эта дверь закрылись.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| {
            panic!("modified nominative subject conflict must be reported: {issues:?}")
        });
    assert_eq!(issue.replacement.as_deref(), Some("дверь закрылась"));
}

#[test]
fn preposed_modified_builder_does_not_duplicate_existing_adjacent_relation() {
    let checker = checker_for(&["эта", "девушка", "пришёл", "пришла"]);
    let issues = checker
        .check_with_options("Эта девушка пришёл.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let subject_issues = issues
        .iter()
        .filter(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .collect::<Vec<_>>();
    assert_eq!(
        subject_issues.len(),
        1,
        "adjacent relation must stay unique: {subject_issues:?}"
    );
    assert_eq!(
        subject_issues[0].replacement.as_deref(),
        Some("девушка пришла")
    );
}
