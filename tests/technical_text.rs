use orthos::technical::{
    is_intentional_mixed_script_compound, span_overlaps_technical, technical_spans,
};
use orthos::text::tokenize;
use orthos::{
    CheckOptions, Checker, Corpus, MorphLexicon, Profile, Span, apply_verified_issue_replacements,
    retain_postcondition_safe_fix_closure,
};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn checker() -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    Checker::with_morph_lexicon(corpus, MorphLexicon::demo())
}

fn strict_options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

fn rule_ids(text: &str) -> BTreeSet<String> {
    checker()
        .check_with_options(text, &strict_options())
        .unwrap()
        .into_issues()
        .into_iter()
        .map(|issue| issue.rule_id.to_string())
        .collect()
}

include!("technical_text/core.rs");
include!("technical_text/exact.rs");
include!("technical_text/markdown.rs");
include!("technical_text/markdown_images.rs");
include!("technical_text/markdown_structure.rs");
include!("technical_text/dotfiles.rs");
include!("technical_text/spelling.rs");
include!("technical_text/negation.rs");

#[test]
fn technical_name_appositive_tail_does_not_steal_subject_role() {
    let checker = checker();
    let options = strict_options();

    let clean = checker
        .check_with_options("Инструменты Rust недоступны.", &options)
        .unwrap()
        .into_issues();
    assert!(
        clean
            .iter()
            .all(|issue| issue.rule_id != "ru.grammar.subject_predicate_agreement_basic"),
        "technical name stole subject role: {clean:?}"
    );

    let dirty = checker
        .check_with_options("Инструменты Rust недоступен.", &options)
        .unwrap()
        .into_issues();
    assert!(
        dirty.iter().any(|issue| {
            issue.rule_id == "ru.grammar.subject_predicate_agreement_basic"
                && issue.replacement.as_deref() == Some("Инструменты Rust недоступны")
        }),
        "head noun must still drive agreement: {dirty:?}"
    );
}

#[test]
fn indeclinable_technical_names_support_nom_acc_without_fake_government_errors() {
    let checker = checker();
    let options = strict_options();

    for clean in [
        "Проверить PostgreSQL и Redis.",
        "Проверить API перед релизом.",
    ] {
        let issues = checker
            .check_with_options(clean, &options)
            .unwrap()
            .into_issues();
        assert!(
            issues
                .iter()
                .all(|issue| issue.rule_id != "ru.grammar.verb_government_basic"),
            "indeclinable direct object produced government noise for {clean}: {issues:?}"
        );
    }

    let dirty = checker
        .check_with_options("PostgreSQL недоступна.", &options)
        .unwrap()
        .into_issues();
    assert!(
        dirty.iter().any(|issue| {
            issue.rule_id == "ru.grammar.subject_predicate_agreement_basic"
                && issue.replacement.as_deref() == Some("PostgreSQL недоступен")
        }),
        "Nom/Acc syncretism must keep subject agreement actionable: {dirty:?}"
    );
}

#[test]
fn quantified_indeclinable_subjects_drive_predicate_number() {
    let checker = checker();
    let options = strict_options();
    for (source, replacement) in [
        ("Два ревью готово.", "Два ревью готовы"),
        ("Два прокси доступен.", "Два прокси доступны"),
        ("Три прокси недоступен.", "Три прокси недоступны"),
    ] {
        let issues = checker
            .check_with_options(source, &options)
            .unwrap()
            .into_issues();
        assert!(
            issues.iter().any(|issue| {
                issue.rule_id == "ru.grammar.subject_predicate_agreement_basic"
                    && issue.replacement.as_deref() == Some(replacement)
            }),
            "missing quantified indeclinable agreement for {source}: {issues:?}"
        );
    }
    for clean in [
        "Одно ревью готово.",
        "Два ревью готовы.",
        "Два прокси доступны.",
        "Три прокси недоступны.",
        "Два часа прошло.",
    ] {
        let issues = checker
            .check_with_options(clean, &options)
            .unwrap()
            .into_issues();
        assert!(
            issues
                .iter()
                .all(|issue| { issue.rule_id != "ru.grammar.subject_predicate_agreement_basic" }),
            "unexpected quantified agreement for {clean}: {issues:?}"
        );
    }
}

#[test]
fn quantified_indeclinable_objects_keep_object_order_safety() {
    let checker = checker();
    let options = strict_options();
    for clean in ["Два ревью вижу.", "Два ревью проверил инженер."]
    {
        let issues = checker
            .check_with_options(clean, &options)
            .unwrap()
            .into_issues();
        assert!(
            issues
                .iter()
                .all(|issue| { issue.rule_id != "ru.grammar.subject_predicate_agreement_basic" }),
            "quantity object order produced subject noise for {clean}: {issues:?}"
        );
    }
}

#[test]
fn predicate_replacement_preserves_e_yo_surface_style_when_variants_are_equivalent() {
    let checker = checker();
    let options = strict_options();
    let issues = checker
        .check_with_options("Деплоймент завершена.", &options)
        .unwrap()
        .into_issues();
    assert!(
        issues.iter().any(|issue| {
            issue.rule_id == "ru.grammar.subject_predicate_agreement_basic"
                && issue.replacement.as_deref() == Some("Деплоймент завершен")
        }),
        "missing е-style replacement: {issues:?}"
    );
    assert!(
        checker
            .check_with_options("Деплоймент завершён.", &options)
            .unwrap()
            .into_issues()
            .is_empty()
    );
}
