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

#[test]
fn maven_and_merge_request_notation_preserve_prose_boundaries() {
    let checker = checker();
    let options = strict_options();
    for (text, atom) in [
        (
            "Зависимость org.postgresql:postgresql обновлена.",
            "org.postgresql:postgresql",
        ),
        (
            "Зависимость (com.example:app:1.2.3) обновлена.",
            "com.example:app:1.2.3",
        ),
        (
            "Зависимость com.example:app:jar:linux:1.2.3 обновлена.",
            "com.example:app:jar:linux:1.2.3",
        ),
        (
            "В течение дня merge request !57 содержит исправление.",
            "!57",
        ),
        ("Проверили MR !123, затем закрыли задачу.", "!123"),
        ("Проверили Merge Request !57.", "!57"),
    ] {
        let spans = technical_spans(text, &tokenize(text));
        let start = text.find(atom).unwrap();
        assert!(
            spans
                .iter()
                .any(|s| s.span == Span::new(start, start + atom.len())),
            "{text}: {spans:?}"
        );
        let issues = checker
            .check_with_options(text, &options)
            .unwrap()
            .into_issues();
        assert!(
            !issues.iter().any(|i| matches!(
                i.rule_id.as_str(),
                "ru.punctuation.no_space_before_mark"
                    | "ru.punctuation.missing_space_after_mark"
                    | "ru.orthography.sentence_initial_capital"
            )),
            "{text}: {issues:?}"
        );
    }
    for (text, atom) in [
        ("Проверили request !57.", "!57"),
        ("Стоп !57 задач осталось.", "!57"),
        ("Проверили MR\n!57.", "!57"),
        ("Проверили MR !57abc.", "!57abc"),
        ("Проверили x.y:слово.", "x.y:слово"),
        ("Проверили foo:bar.", "foo:bar"),
        ("Проверили foo..bar:baz.", "foo..bar:baz"),
    ] {
        let spans = technical_spans(text, &tokenize(text));
        let start = text.find(atom).unwrap();
        // Other preexisting generic atom heuristics can classify malformed
        // dotted/digit-containing identifiers. They must not acquire the
        // coordinate or contextual reference classification.
        assert!(
            !spans
                .iter()
                .any(|s| s.span == Span::new(start, start + atom.len())
                    && s.kind == orthos::technical::TechnicalSpanKind::EmailOrCoordinate),
            "{text}: {spans:?}"
        );
        if atom == "!57" {
            assert!(
                !span_overlaps_technical(&spans, Span::new(start, start + atom.len())),
                "{text}: {spans:?}"
            );
        }
    }
    for text in [
        "Проверили MR !57 , затем закрыли задачу.",
        "Зависимость org.postgresql:postgresql , затем обновлена.",
    ] {
        assert!(
            rule_ids(text).contains("ru.punctuation.no_space_before_mark"),
            "{text}"
        );
    }
    for text in [
        "Проверили MR !57. сервис готов.",
        "Зависимость org.postgresql:postgresql. сервис готов.",
    ] {
        assert!(
            rule_ids(text).contains("ru.orthography.sentence_initial_capital"),
            "{text}"
        );
    }
    assert!(
        rule_ids("Стоп!57 задач осталось.").contains("ru.punctuation.missing_space_after_mark")
    );
    assert!(rule_ids("Причина:ошибка.").contains("ru.punctuation.missing_space_after_mark"));
}

#[test]
fn numeric_sentence_initial_and_reference_line_boundaries() {
    for text in [
        "Стоп! 57 задач осталось.",
        "2026 год завершится скоро.",
        "57 задач осталось.",
    ] {
        assert!(
            !rule_ids(text).contains("ru.orthography.sentence_initial_capital"),
            "{text}"
        );
    }
    assert!(
        rule_ids("57 задач осталось. сервис готов.")
            .contains("ru.orthography.sentence_initial_capital")
    );
    for (text, expected) in [
        ("Готово.\nMR !57", true),
        ("Готово.\r\nMerge Request !57", true),
        ("Merge\nrequest !57", false),
        ("MR\n!57", false),
    ] {
        let start = text.find("!57").unwrap();
        let spans = technical_spans(text, &tokenize(text));
        assert_eq!(
            span_overlaps_technical(&spans, Span::new(start, start + 3)),
            expected,
            "{text}: {spans:?}"
        );
    }
}

#[test]
fn visible_comma_before_single_line_break_preserves_lowercase_continuation() {
    const RULE: &str = "ru.orthography.sentence_initial_capital";
    for (text, expected) in [
        ("Мы проверили журнал,\nзатем обновили конфигурацию.", false),
        (
            "Когда поступит ответ,\r\nоператор продолжит проверку.",
            false,
        ),
        ("Проверка завершена.\nрезультаты сохранены.", true),
        ("Проверка завершена,\n\nрезультаты сохранены.", true),
        // Markdown heading boundaries already abstain in the baseline;
        // this regression must preserve that behavior, not change it.
        ("# Заголовок,\nпроверка завершена.", false),
        ("Первая строка\nвторая строка.", true),
    ] {
        assert_eq!(rule_ids(text).contains(RULE), expected, "{text}");
    }
}
