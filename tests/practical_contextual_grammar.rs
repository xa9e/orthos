use orthos::{CheckOptions, Checker, Corpus, Profile};
use std::path::PathBuf;

fn checker() -> Checker {
    Checker::new(Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap())
}

fn options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

#[test]
fn compound_one_reports_number_and_preserves_valid_syncretic_forms() {
    let checker = checker();
    for (wrong, correct, expected) in [
        (
            "Сервис обработал двадцать один запросов.",
            "Сервис обработал двадцать один запрос.",
            "двадцать один запрос",
        ),
        (
            "В каталоге лежит сто один файлов.",
            "В каталоге лежит сто один файл.",
            "сто один файл",
        ),
    ] {
        let issues = checker
            .check_with_options(wrong, &options())
            .unwrap()
            .into_issues();
        let issue = issues
            .iter()
            .find(|i| i.rule_id == "ru.grammar.compound_numeral_nominal_group_agreement_basic")
            .unwrap_or_else(|| panic!("{wrong}: {issues:?}"));
        assert_eq!(issue.replacement.as_deref(), Some(expected), "{wrong}");
        let issues = checker
            .check_with_options(correct, &options())
            .unwrap()
            .into_issues();
        assert!(
            !issues
                .iter()
                .any(|i| i.rule_id == "ru.grammar.compound_numeral_nominal_group_agreement_basic"),
            "{correct}: {issues:?}"
        );
    }
}

#[test]
fn indefinite_personal_fronted_objects_do_not_become_subjects() {
    let checker = checker();
    for text in [
        "Срок поставки перенесли с декабря на январь.",
        "Срок перенесли на январь.",
        "Срок поставки перенесут на январь.",
        "Поставку перенесли на январь.",
    ] {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        assert!(
            !issues
                .iter()
                .any(|i| i.rule_id.as_str().contains("subject_predicate_agreement")),
            "{text}: {issues:?}"
        );
    }
    for text in ["Она перенесли срок.", "Срок поставки закончились."]
    {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        assert!(
            issues
                .iter()
                .any(|i| i.rule_id.as_str().contains("subject_predicate_agreement")),
            "{text}: {issues:?}"
        );
    }
}

#[test]
fn after_event_rule_preserves_verbatim_scholarly_quote_not_direct_speech() {
    let checker = checker();
    for (text, expected) in [
        (
            "Исследователь процитировал реплику «по приезду домой» без нормализации авторской речи.",
            false,
        ),
        ("По приезду домой он сразу позвонил.", true),
        ("Он сказал: «По приезду домой я позвоню».", true),
    ] {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        assert_eq!(
            issues
                .iter()
                .any(|i| i.rule_id == "ru.grammar.after_event_po_case_seed"),
            expected,
            "{text}: {issues:?}"
        );
    }
}
