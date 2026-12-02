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

#[test]
fn native_indefinite_personal_roles_preserve_true_subject_conflicts() {
    use orthos::MorphLexicon;
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let morph = MorphLexicon::parse_tsv(concat!(
        "решение\tрешение\tNOUN\tneut|sing|nomn|inan\n",
        "решение\tрешение\tNOUN\tneut|sing|accs|inan\n",
        "поддержали\tподдержать\tVERB\tVERB|plur|past|indc|tran\n",
        "поддержал\tподдержать\tVERB\tVERB|sing|masc|past|indc|tran\n",
        "у\tу\tNOUN\tsing|nomn|Name|Fixd\n",
        "дома\tдом\tNOUN\tmasc|sing|gent|inan\n",
        "дома\tдома\tADVB\tADVB\n",
        "сделали\tсделать\tVERB\tVERB|plur|past|indc|tran\n",
        "сотрудник\tсотрудник\tNOUN\tmasc|sing|nomn|anim\n",
        "исчезли\tисчезнуть\tVERB\tVERB|plur|past|indc|intr\n",
        "архив\tархив\tNOUN\tmasc|sing|nomn|inan\n",
        "архив\tархив\tNOUN\tmasc|sing|accs|inan\n",
        "передадут\tпередать\tVERB\tVERB|plur|futr|3per|indc|tran\n",
    ));
    let checker = Checker::with_morph_lexicon(corpus, morph);
    for (text, expected) in [
        ("Решение поддержали.", false),
        ("Архив передадут.", false),
        ("У дома сделали.", false),
        ("Сотрудник поддержали.", true),
        ("Архив исчезли.", true),
    ] {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        assert_eq!(
            issues
                .iter()
                .any(|i| i.rule_id.as_str().contains("subject_predicate_agreement")),
            expected,
            "{text}: {issues:?}"
        );
    }
}
