use orthos::syntax::{LinguisticFactStore, MorphosyntacticRelationKind};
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
fn fixed_postpositive_possessive_can_bridge_subject_and_predicate() {
    let checker = checker_for(&[
        "ведь",
        "сын",
        "сына",
        "ее",
        "были",
        "был",
        "немым",
        "книгу",
        "прочитал",
        "мастер",
    ]);
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let fact_forms = ["ведь", "сын", "ее", "были", "немым"]
        .into_iter()
        .map(str::to_owned)
        .collect::<BTreeSet<_>>();
    let fact_morph = MorphLexicon::load_cache_for_forms(
        root.join("data/lexicon/opencorpora.bincache"),
        &fact_forms,
    )
    .expect("OpenCorpora cache loads");
    let facts = LinguisticFactStore::new("Ведь сын ее были немым!", &fact_morph);
    let subject_relation = facts.morphosyntax().relations().iter().find(|relation| {
        relation.kind == MorphosyntacticRelationKind::SubjectPredicateAgreement
            && relation.governor.token.text == "сын"
            && relation.dependent.token.text == "были"
    });
    assert!(
        subject_relation.is_some(),
        "postpositive possessive relation must exist; ambiguity={:#?}; relations={:#?}",
        facts.ambiguity(),
        facts.morphosyntax().relations()
    );

    let issues = checker
        .check_with_options("Ведь сын ее были немым!", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| {
            panic!("postpositive possessive subject conflict must be reported: {issues:?}")
        });
    assert_eq!(issue.replacement.as_deref(), Some("сын ее был"));

    for text in [
        "Ведь сын ее был немым!",
        "Сына ее были немым!",
        "Книгу ее прочитал мастер.",
    ] {
        let issues = checker
            .check_with_options(text, &strict_options())
            .expect("checker succeeds")
            .into_issues();
        assert!(
            issues
                .iter()
                .all(|issue| issue.rule_id != "ru.grammar.subject_predicate_agreement_basic"),
            "possessive bridge must stay conservative for {text}: {issues:?}"
        );
    }
}
