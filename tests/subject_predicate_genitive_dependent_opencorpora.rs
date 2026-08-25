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
fn genitive_dependent_can_bridge_subject_to_finite_copula() {
    let checker = checker_for(&[
        "просто",
        "теперь",
        "конец",
        "дороги",
        "было",
        "был",
        "близок",
        "директор",
        "школы",
        "была",
        "довольна",
        "город",
        "москва",
        "большим",
    ]);
    let issues = checker
        .check_with_options("Просто теперь конец дороги было близок.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| {
            panic!("genitive-dependent subject conflict must be reported: {issues:?}")
        });
    assert_eq!(issue.replacement.as_deref(), Some("конец дороги был"));

    for text in [
        "Просто теперь конец дороги был близок.",
        "Директор школы была довольна.",
        "Город Москва был большим.",
        "Слова народа будет достаточно.",
    ] {
        let issues = checker
            .check_with_options(text, &strict_options())
            .expect("checker succeeds")
            .into_issues();
        assert!(
            issues
                .iter()
                .all(|issue| { issue.rule_id != "ru.grammar.subject_predicate_agreement_basic" }),
            "genitive-dependent proof must stay conservative for {text}: {issues:?}"
        );
    }
}
