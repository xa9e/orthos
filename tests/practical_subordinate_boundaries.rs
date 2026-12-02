use orthos::{CheckOptions, Checker, Corpus, Profile, apply_verified_issue_replacements};
use serde_json::Value;
use std::path::PathBuf;

const OPEN: &str = "ru.punctuation.comma_before_subordinator_basic";
const INITIAL: &str = "ru.punctuation.initial_subordinate_clause_comma";

#[test]
fn subordinate_boundaries_produce_exact_edits_and_preserve_controls() {
    let checker = Checker::new(
        Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap(),
    );
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    for line in
        include_str!("../testdata/fixtures/eval/practical_subordinate_boundaries.jsonl").lines()
    {
        let row: Value = serde_json::from_str(line).unwrap();
        let text = row["input"].as_str().unwrap();
        let corrected = row["correction"].as_str().unwrap();
        let issues = checker
            .check_with_options(text, &options)
            .unwrap()
            .into_issues();
        let relevant = issues
            .iter()
            .filter(|issue| matches!(issue.rule_id.as_str(), OPEN | INITIAL))
            .collect::<Vec<_>>();
        if text == corrected {
            assert!(relevant.is_empty(), "{text}: {relevant:?}");
            continue;
        }
        let rule = row["expectations"]["input_must_trigger"][0]
            .as_str()
            .unwrap();
        assert_eq!(relevant.len(), 1, "{text}: {issues:?}");
        let issue = relevant[0];
        assert_eq!(issue.rule_id.as_str(), rule, "{text}");
        assert_eq!(
            format!(
                "{}{}{}",
                &text[..issue.span.start],
                issue.replacement.as_deref().unwrap(),
                &text[issue.span.end..]
            ),
            corrected,
            "{text}"
        );
        assert!(
            issue.proof.as_ref().is_some_and(|p| p.is_actionable()),
            "{text}"
        );
        let issues = checker
            .check_with_options(corrected, &options)
            .unwrap()
            .into_issues();
        assert!(
            !issues
                .iter()
                .any(|issue| matches!(issue.rule_id.as_str(), OPEN | INITIAL)),
            "{corrected}: {issues:?}"
        );
    }
}

#[test]
fn punctuation_repair_subsumes_spacing_normalization_and_is_idempotent() {
    let checker = Checker::new(
        Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap(),
    );
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    for (text, expected) in [
        ("Я знаю  что он придёт.", "Я знаю, что он придёт."),
        (
            "Если сеть работает  новая система отвечает.",
            "Если сеть работает, новая система отвечает.",
        ),
        ("Я знаю   что он придёт.", "Я знаю, что он придёт."),
    ] {
        let checked = checker.check_with_options(text, &options).unwrap();
        let fixed = apply_verified_issue_replacements(text, checked.checked_issues());
        assert_eq!(fixed.text(), expected, "{text}");
        assert_eq!(fixed.applied().len(), 1, "{text}");
        let checked = checker.check_with_options(fixed.text(), &options).unwrap();
        let second = apply_verified_issue_replacements(fixed.text(), checked.checked_issues());
        assert_eq!(second.text(), expected);
        assert!(second.applied().is_empty());
    }
}
