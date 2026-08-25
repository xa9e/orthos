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
fn personal_subject_can_cross_bounded_object_and_adverb_span() {
    let checker = checker_for(&["так", "я", "название", "сразу", "придумаем", "придумаю"]);
    let issues = checker
        .check_with_options("Так я название сразу придумаем.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| {
            panic!("bounded personal-subject conflict must be reported: {issues:?}")
        });
    assert_eq!(
        issue.replacement.as_deref(),
        Some("я название сразу придумаю")
    );

    let clean = checker
        .check_with_options("Так я название сразу придумаю.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert!(
        clean
            .iter()
            .all(|issue| issue.rule_id != "ru.grammar.subject_predicate_agreement_basic")
    );
}

#[test]
fn personal_subject_can_cross_oblique_object_and_negation() {
    let checker = checker_for(&["мы", "никого", "не", "стану", "станем", "давить"]);
    let issues = checker
        .check_with_options("Мы никого не стану давить.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| panic!("personal subject must survive object+negation: {issues:?}"));
    assert_eq!(issue.replacement.as_deref(), Some("Мы никого не станем"));
}

#[test]
fn past_number_conflict_is_detected_even_when_gender_cannot_be_reconstructed() {
    let checker = checker_for(&[
        "а",
        "ты",
        "сколько",
        "всего",
        "захотели",
        "захотел",
        "захотела",
    ]);
    let issues = checker
        .check_with_options("А ты сколько всего захотели!", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| {
            panic!("number conflict must be reportable without guessing gender: {issues:?}")
        });
    assert!(issue.replacement.is_none());
}

#[test]
fn particle_bylo_defers_to_following_finite_predicate() {
    let checker = checker_for(&["он", "было", "ушёл", "уже"]);
    for text in ["Он было ушёл.", "Он было уже ушёл."] {
        let issues = checker
            .check_with_options(text, &strict_options())
            .expect("checker succeeds")
            .into_issues();
        assert!(
            issues
                .iter()
                .all(|issue| { issue.rule_id != "ru.grammar.subject_predicate_agreement_basic" }),
            "particle было before a later finite predicate must not become a copula for {text}: {issues:?}"
        );
    }
}

#[test]
fn personal_subject_span_projects_byli_and_suppresses_discarded_noun_head() {
    let checker = checker_for(&[
        "а",
        "ты",
        "в",
        "большом",
        "были",
        "был",
        "старинные",
        "сохранились",
    ]);
    let issues = checker
        .check_with_options("А ты в Большом были?", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let subject_issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| panic!("personal subject must reach finite быть: {issues:?}"));
    assert!(subject_issue.replacement.is_none());
    assert!(
        issues
            .iter()
            .all(|issue| { issue.rule_id != "ru.grammar.nominal_group_modifier_agreement_basic" }),
        "typed predicate role must suppress noun-head homonym diagnostic: {issues:?}"
    );

    for text in ["А ты в Большом был?", "Старинные были сохранились."]
    {
        let issues = checker
            .check_with_options(text, &strict_options())
            .expect("checker succeeds")
            .into_issues();
        assert!(
            issues.iter().all(|issue| {
                issue.rule_id != "ru.grammar.subject_predicate_agreement_basic"
                    && issue.rule_id != "ru.grammar.nominal_group_modifier_agreement_basic"
            }),
            "correct/non-predicate noun usage must stay clean for {text}: {issues:?}"
        );
    }
}
