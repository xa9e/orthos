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
fn actionable_prepositional_scope_can_bridge_subject_and_predicate() {
    let checker = checker_for(&[
        "пол",
        "на",
        "кафедре",
        "не",
        "провалилось",
        "провалился",
        "покрасили",
        "рабочие",
        "девушка",
        "в",
        "офисе",
        "написал",
        "написала",
        "письмо",
    ]);
    for (text, replacement) in [
        ("Пол на кафедре не провалилось.", None),
        (
            "Девушка в офисе написал письмо.",
            Some("Девушка в офисе написала"),
        ),
    ] {
        let issues = checker
            .check_with_options(text, &strict_options())
            .expect("checker succeeds")
            .into_issues();
        let issue = issues
            .iter()
            .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
            .unwrap_or_else(|| {
                panic!("PP-bridged subject conflict must be reported for {text}: {issues:?}")
            });
        assert_eq!(issue.replacement.as_deref(), replacement, "{text}");
    }

    for text in [
        "Пол на кафедре не провалился.",
        "Девушка в офисе написала письмо.",
        "Пол на кафедре покрасили рабочие.",
        "Я слышал, что по морю приплыли враги.",
        "Мастер на все руки Кью в книге отсутствовало.",
    ] {
        let issues = checker
            .check_with_options(text, &strict_options())
            .expect("checker succeeds")
            .into_issues();
        assert!(
            issues
                .iter()
                .all(|issue| { issue.rule_id != "ru.grammar.subject_predicate_agreement_basic" }),
            "PP bridge must stay conservative for {text}: {issues:?}"
        );
    }
}
