use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
use std::collections::BTreeSet;
use std::path::PathBuf;

const ORDER_RULE: &str = "ru.grammar.subject_predicate_order_expanded";
const BASIC_RULE: &str = "ru.grammar.subject_predicate_agreement_basic";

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

fn order_issue<'a>(issues: &'a [orthos::Issue], text: &str) -> &'a orthos::Issue {
    issues
        .iter()
        .find(|issue| issue.rule_id == ORDER_RULE)
        .unwrap_or_else(|| {
            panic!("order-expanded conflict must be reported for {text}: {issues:?}")
        })
}

#[test]
fn predicate_before_long_modified_subject_is_detected() {
    let checker = checker_for(&[
        "работают",
        "работает",
        "новый",
        "основной",
        "резервный",
        "сервис",
    ]);
    let text = "Работают новый основной резервный сервис.";
    let issues = checker
        .check_with_options(text, &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert_eq!(
        order_issue(&issues, text).replacement.as_deref(),
        Some("Работает новый основной резервный сервис")
    );

    let clean = checker
        .check_with_options(
            "Работает новый основной резервный сервис.",
            &strict_options(),
        )
        .expect("checker succeeds")
        .into_issues();
    assert!(clean.iter().all(|issue| issue.rule_id != ORDER_RULE));
}

#[test]
fn postposed_personal_pronoun_can_cross_one_transparent_particle() {
    let checker = checker_for(&["сработал", "сработали", "именно", "они"]);
    let text = "Сработал именно они.";
    let issues = checker
        .check_with_options(text, &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert_eq!(
        order_issue(&issues, text).replacement.as_deref(),
        Some("Сработали именно они")
    );

    let clean = checker
        .check_with_options("Сработали именно они.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert!(clean.iter().all(|issue| issue.rule_id != ORDER_RULE));
}

#[test]
fn genitive_dependent_subject_can_reach_proven_intransitive_finite_predicate() {
    let checker = checker_for(&[
        "очередь",
        "сообщений",
        "переполнились",
        "переполнилась",
        "к",
        "утру",
        "модули",
        "приложения",
        "загружается",
        "загружаются",
        "при",
        "старте",
    ]);
    let text = "Очередь сообщений переполнились к утру.";
    let issues = checker
        .check_with_options(text, &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert_eq!(
        order_issue(&issues, text).replacement.as_deref(),
        Some("Очередь сообщений переполнилась")
    );

    // `приложения` is both GEN.SG and NOM.PL.  That competing nominative
    // parse makes the head/dependent structure insufficiently certain.
    let ambiguous = checker
        .check_with_options(
            "Модули приложения загружается при старте.",
            &strict_options(),
        )
        .expect("checker succeeds")
        .into_issues();
    assert!(ambiguous.iter().all(|issue| issue.rule_id != ORDER_RULE));
}

#[test]
fn expanded_order_logic_skips_existing_coverage_and_ambiguous_boundaries() {
    let checker = checker_for(&[
        "сервис",
        "в",
        "кластере",
        "работают",
        "работает",
        "перезапустились",
        "перезапустился",
        "ник",
        "сменило",
        "приложение",
        "модуль",
        "и",
        "работает",
        "причина",
        "сбоя",
        "устаревшие",
        "настройки",
        "он",
        "было",
        "ушёл",
    ]);

    let existing = checker
        .check_with_options(
            "Сервис в кластере перезапустились ночью.",
            &strict_options(),
        )
        .expect("checker succeeds")
        .into_issues();
    assert!(existing.iter().any(|issue| issue.rule_id == BASIC_RULE));
    assert!(existing.iter().all(|issue| issue.rule_id != ORDER_RULE));

    for text in [
        "Ник сменило приложение.",
        "Модуль и сервис работает в одном процессе.",
        "Главная причина сбоя — устаревшие настройки.",
        "Главная причина сбоя устаревшие настройки.",
        "Он было ушёл.",
    ] {
        let issues = checker
            .check_with_options(text, &strict_options())
            .expect("checker succeeds")
            .into_issues();
        assert!(
            issues.iter().all(|issue| issue.rule_id != ORDER_RULE),
            "ambiguous/non-agreement boundary must be skipped for {text}: {issues:?}"
        );
    }
}
