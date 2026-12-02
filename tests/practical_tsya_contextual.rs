use orthos::{CheckOptions, Checker, Corpus, Profile, RuleId};
use serde_json::Value;
use std::path::PathBuf;

const RULE: &str = "ru.orthography.tsya_tsya_context_heuristic";

fn checker() -> Checker {
    Checker::new(Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap())
}

fn options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
        .rule_filter
        .include_rule_ids
        .insert(RuleId::new(RULE).unwrap());
    options
}

#[test]
fn contextual_tsya_regressions_match_exact_spans_and_replacements() {
    let checker = checker();
    let options = options();
    let fixture = include_str!("../testdata/fixtures/eval/practical_tsya_contextual.jsonl");
    for row in fixture
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
    {
        let input = row["input"].as_str().unwrap();
        let correction = row["correction"].as_str().unwrap();
        let issues = checker
            .check_with_options(input, &options)
            .unwrap()
            .into_issues();
        if input == correction {
            assert!(issues.is_empty(), "{input}: {issues:?}");
            continue;
        }
        let expected = &row["metadata"]["expected_issues"][0];
        let start = expected["start"].as_u64().unwrap() as usize;
        let end = expected["end"].as_u64().unwrap() as usize;
        let replacement = expected["replacement_any_of"][0].as_str().unwrap();
        assert_eq!(issues.len(), 1, "{input}: {issues:?}");
        let issue = &issues[0];
        assert_eq!((issue.span.start, issue.span.end), (start, end), "{input}");
        assert_eq!(issue.replacement.as_deref(), Some(replacement), "{input}");
        assert_eq!(
            format!("{}{}{}", &input[..start], replacement, &input[end..]),
            correction
        );
        assert!(
            checker
                .check_with_options(correction, &options)
                .unwrap()
                .into_issues()
                .is_empty(),
            "{correction}"
        );
    }
}

#[test]
fn ambiguous_missing_punctuation_does_not_trigger_a_speculative_infinitive_fix() {
    let checker = checker();
    for text in [
        "Может случится чудо.",
        "Мы решили вернутся ли они завтра.",
        "Он учиться в столицу приехал.",
        "Он учиться не обязан.",
    ] {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        assert!(issues.is_empty(), "{text}: {issues:?}");
    }
}

#[test]
fn complete_profile_consolidates_legacy_phrase_and_contextual_diagnostics() {
    let checker = checker();
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    for (text, expected) in [
        ("Нужно заранее подготовится к встрече.", "подготовиться"),
        ("Мы решили остатся дома.", "остаться"),
        ("Важно научится слушать собеседника.", "научиться"),
    ] {
        let issues = checker
            .check_with_options(text, &options)
            .unwrap()
            .into_issues();
        let endings = issues
            .iter()
            .filter(|i| i.rule_id.as_str().starts_with("ru.orthography.tsya_"))
            .collect::<Vec<_>>();
        assert_eq!(endings.len(), 1, "{text}: {issues:?}");
        assert_eq!(endings[0].replacement.as_deref(), Some(expected));
        assert!(!text[endings[0].span.start..endings[0].span.end].contains(' '));
    }
    for text in [
        "Он учиться должен.",
        "Он учиться, а не работать приехал.",
        "В примере `Нужно заранее подготовится` сохранена опечатка.",
    ] {
        let issues = checker
            .check_with_options(text, &options)
            .unwrap()
            .into_issues();
        assert!(
            !issues
                .iter()
                .any(|i| i.rule_id.as_str().starts_with("ru.orthography.tsya_")),
            "{text}: {issues:?}"
        );
    }
}
