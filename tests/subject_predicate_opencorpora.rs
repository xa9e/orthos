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
fn transparent_adverbial_gap_reaches_subject_predicate_detector() {
    let checker = checker_for(&["ник", "просто", "повторило", "повторил", "ее", "поступок"]);
    let issues = checker
        .check_with_options("Ник просто повторило ее поступок.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| {
            panic!("bounded subject-predicate conflict must be reported: {issues:?}")
        });
    assert_eq!(issue.replacement.as_deref(), Some("Ник просто повторил"));
}

#[test]
fn transparent_adverbial_gap_keeps_correct_sentence_clean() {
    let checker = checker_for(&["ник", "просто", "повторил", "ее", "поступок"]);
    let issues = checker
        .check_with_options("Ник просто повторил ее поступок.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert!(
        issues
            .iter()
            .all(|issue| { issue.rule_id != "ru.grammar.subject_predicate_agreement_basic" }),
        "correct bounded relation must stay clean: {issues:?}"
    );
}

#[test]
fn nominal_object_is_not_transparent_subject_predicate_gap() {
    let checker = checker_for(&["ник", "решение", "повторило", "повторил"]);
    let issues = checker
        .check_with_options("Ник решение повторило.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert!(
        issues
            .iter()
            .all(|issue| { issue.rule_id != "ru.grammar.subject_predicate_agreement_basic" }),
        "object gap must not create a long subject-predicate relation: {issues:?}"
    );
}

#[test]
fn sentence_initial_conjunction_can_precede_simple_subject() {
    let checker = checker_for(&[
        "а",
        "девушка",
        "ушло",
        "ушла",
        "домой",
        "сорока",
        "и",
        "ушли",
    ]);
    let issues = checker
        .check_with_options("А девушка ушло домой.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| {
            panic!("initial-conjunction subject conflict must be reported: {issues:?}")
        });
    assert_eq!(issue.replacement.as_deref(), Some("девушка ушла"));

    let clean = checker
        .check_with_options("А девушка ушла домой.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert!(
        clean
            .iter()
            .all(|issue| issue.rule_id != "ru.grammar.subject_predicate_agreement_basic")
    );

    let coordinated = checker
        .check_with_options("Сорока и девушка ушло домой.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert!(
        coordinated.iter().all(|issue| {
            issue.rule_id != "ru.grammar.subject_predicate_agreement_basic"
                || issue.replacement.as_deref() != Some("девушка ушла")
        }),
        "internal conjunction must not degrade coordination into a singular simple subject: {coordinated:?}"
    );
}

#[test]
fn adjacent_subject_role_projection_removes_irrelevant_name_homonyms() {
    let checker = checker_for(&[
        "поэтому",
        "ник",
        "следило",
        "следил",
        "только",
        "за",
        "микой",
        "воркеры",
        "вижу",
        "дверь",
        "закрыл",
        "мастер",
    ]);
    let issues = checker
        .check_with_options("Поэтому Ник следило только за Микой.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| {
            panic!("projected proper subject conflict must be reported: {issues:?}")
        });
    assert_eq!(issue.replacement.as_deref(), Some("Ник следил"));

    for text in [
        "Воркеры вижу.",
        "Дверь закрыл мастер.",
        "Поэтому Ник следил только за Микой.",
    ] {
        let issues = checker
            .check_with_options(text, &strict_options())
            .expect("checker succeeds")
            .into_issues();
        assert!(
            issues
                .iter()
                .all(|issue| issue.rule_id != "ru.grammar.subject_predicate_agreement_basic"),
            "contextual subject projection must stay conservative for {text}: {issues:?}"
        );
    }
}

#[test]
fn bounded_subject_context_projects_particle_homonym_of_finite_predicate() {
    let checker = checker_for(&["серж", "не", "было", "был", "очень", "богат"]);
    let issues = checker
        .check_with_options("Серж не было очень богат.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| {
            panic!("finite+particle homonym must project in bounded subject context: {issues:?}")
        });
    assert_eq!(issue.replacement.as_deref(), Some("Серж не был"));

    let clean = checker
        .check_with_options("Серж не был очень богат.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert!(
        clean
            .iter()
            .all(|issue| issue.rule_id != "ru.grammar.subject_predicate_agreement_basic")
    );
}

#[test]
fn sentence_initial_da_i_prefix_does_not_block_simple_subject() {
    let checker = checker_for(&["да", "и", "солнце", "не", "помогут", "поможет"]);
    let issues = checker
        .check_with_options("Да и солнце не помогут.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| {
            panic!("initial `да и` must license following simple subject: {issues:?}")
        });
    assert_eq!(issue.replacement.as_deref(), Some("солнце не поможет"));

    let clean = checker
        .check_with_options("Да и солнце не поможет.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert!(
        clean
            .iter()
            .all(|issue| issue.rule_id != "ru.grammar.subject_predicate_agreement_basic")
    );
}

#[test]
fn adverbial_middle_can_outvote_irrelevant_oblique_homonyms() {
    let checker = checker_for(&["тогда", "ты", "уже", "знаете", "знаешь", "о", "чародее"]);
    let issues = checker
        .check_with_options("Тогда ты уже знаете о Чародее.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| {
            panic!("adverbial-role projection must preserve subject-predicate edge: {issues:?}")
        });
    assert_eq!(issue.replacement.as_deref(), Some("ты уже знаешь"));

    let clean = checker
        .check_with_options("Тогда ты уже знаешь о Чародее.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert!(
        clean
            .iter()
            .all(|issue| issue.rule_id != "ru.grammar.subject_predicate_agreement_basic")
    );
}

#[test]
fn sentence_initial_conjunction_can_precede_postposed_modified_subject() {
    let checker = checker_for(&["и", "назывался", "называлась", "эта", "стоянка"]);
    let issues = checker
        .check_with_options("И назывался эта стоянка.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .unwrap_or_else(|| {
            panic!("postposed modified subject conflict must be reported: {issues:?}")
        });
    assert_eq!(issue.replacement.as_deref(), Some("называлась эта стоянка"));

    let clean = checker
        .check_with_options("И называлась эта стоянка.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert!(
        clean
            .iter()
            .all(|issue| { issue.rule_id != "ru.grammar.subject_predicate_agreement_basic" }),
        "correct postposed modified subject must stay clean: {clean:?}"
    );
}
