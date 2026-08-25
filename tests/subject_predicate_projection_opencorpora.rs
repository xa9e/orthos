use orthos::syntax::{AgreementGraphEdgeKind, LinguisticFactStore};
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
fn adjacent_proper_name_subject_conflict_reaches_typed_graph() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let forms = [
        "ник",
        "переиграло",
        "переиграл",
        "ее",
        "в",
        "астероидном",
        "рое",
    ];
    let form_set = forms
        .iter()
        .map(|value| (*value).to_owned())
        .collect::<BTreeSet<_>>();
    let morph = MorphLexicon::load_cache_for_forms(
        root.join("data/lexicon/opencorpora.bincache"),
        &form_set,
    )
    .expect("OpenCorpora cache loads");
    let facts = LinguisticFactStore::new("Ник переиграло ее в астероидном рое.", &morph);
    let subject_edges = facts
        .agreement_graph()
        .edges()
        .iter()
        .filter(|edge| edge.kind == AgreementGraphEdgeKind::SubjectPredicate)
        .collect::<Vec<_>>();
    assert!(
        subject_edges.iter().any(|edge| edge.is_conflict()),
        "adjacent proper-name subject must produce typed conflict: {subject_edges:#?}; all={:#?}",
        facts.agreement_graph().edges()
    );

    let checker = checker_for(&forms);
    let issues = checker
        .check_with_options("Ник переиграло ее в астероидном рое.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| panic!("typed adjacent conflict must reach detector: {issues:?}"));
    assert_eq!(issue.replacement.as_deref(), Some("Ник переиграл"));

    let fronted_object = checker
        .check_with_options("Ник сменило приложение.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert!(
        fronted_object
            .iter()
            .all(|issue| { issue.rule_id != "ru.grammar.subject_predicate_agreement_basic" }),
        "postposed nominative subject must keep sentence-initial syncretic object safe: {fronted_object:?}"
    );
}

#[test]
fn adjacent_byli_noun_homonym_projects_to_finite_copula() {
    let checker = checker_for(&[
        "он",
        "были",
        "был",
        "современен",
        "современником",
        "епископа",
        "кадуареда",
        "старинные",
        "были",
        "сохранились",
    ]);
    let issues = checker
        .check_with_options(
            "Он были современником епископа Кадуареда.",
            &strict_options(),
        )
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| {
            panic!("finite быть must outvote noun быль in subject-predicate slot: {issues:?}")
        });
    assert_eq!(issue.replacement.as_deref(), Some("Он был"));

    let noun_usage = checker
        .check_with_options("Старинные были сохранились.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert!(
        noun_usage
            .iter()
            .all(|issue| issue.rule_id != "ru.grammar.subject_predicate_agreement_basic"),
        "noun быль must remain available outside a proven subject-predicate slot: {noun_usage:?}"
    );
}

#[test]
fn postposed_finite_copula_projects_safe_homonyms_and_syncretic_subject() {
    let checker = checker_for(&[
        "была",
        "был",
        "было",
        "канун",
        "второго",
        "стрелецкого",
        "бунта",
        "в",
        "собственности",
        "плебании",
        "также",
        "корчма",
        "у",
        "жени",
        "были",
        "другой",
        "командир",
        "дело",
        "он",
        "ушёл",
    ]);
    for (text, replacement) in [
        ("Была день.", "Был день"),
        ("В собственности плебании также было корчма.", "была корчма"),
        ("У Жени были другой командир.", "был другой командир"),
    ] {
        let issues = checker
            .check_with_options(text, &strict_options())
            .expect("checker succeeds")
            .into_issues();
        let issue = issues
            .iter()
            .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
            .unwrap_or_else(|| {
                panic!("postposed copula conflict must be reported for {text}: {issues:?}")
            });
        assert_eq!(issue.replacement.as_deref(), Some(replacement), "{text}");
    }

    for text in [
        "Был день.",
        "В собственности плебании также была корчма.",
        "У Жени был другой командир.",
        "Было дело.",
        "Он было ушёл.",
        "Смыслом этого было якобы: \"С маленьким придут много крови\".",
    ] {
        let issues = checker
            .check_with_options(text, &strict_options())
            .expect("checker succeeds")
            .into_issues();
        assert!(
            issues
                .iter()
                .all(|issue| issue.rule_id != "ru.grammar.subject_predicate_agreement_basic"),
            "correct/particle copula context must stay clean for {text}: {issues:?}"
        );
    }
}
