use orthos::{
    CheckOptions, Checker, Corpus, Detector, apply_editor_issue_replacements,
    apply_verified_issue_replacements,
};

fn exact_spelling() -> (Checker, CheckOptions) {
    let checker = Checker::new(Corpus::load_embedded().unwrap());
    let mut options = CheckOptions::default();
    options.rule_filter.include_rule_ids = checker
        .corpus()
        .rules()
        .iter()
        .filter(|rule| matches!(rule.detector, Detector::ConfusableTokens { .. }))
        .map(|rule| rule.id.clone())
        .collect();
    (checker, options)
}

#[test]
fn common_message_errors_give_direct_fixes_without_full_dictionary_or_punctuation_edits() {
    let (checker, options) = exact_spelling();
    for (text, fixed) in [
        ("если подумать обстрактно", "если подумать абстрактно"),
        (
            "😃 «если подумать обстрактно»",
            "😃 «если подумать абстрактно»",
        ),
        ("он написал: \"превет\"", "он написал: \"привет\""),
        ("Обстрактные идеи", "Абстрактные идеи"),
        ("ОБСТРАКЦИЯ", "АБСТРАКЦИЯ"),
        ("извени, я опаздаю", "извини, я опоздаю"),
        ("превет, как дела?", "привет, как дела?"),
        ("пожалуста, обьясни", "пожалуйста, объясни"),
        ("напишеш в коментариях?", "напишешь в комментариях?"),
        ("пойдём вмесет", "пойдём вместе"),
        ("черезчур интерестно", "чересчур интересно"),
        ("ждём следущую неделю", "ждём следующую неделю"),
        ("спосибо за учавстие", "спасибо за участие"),
        ("количество сообшений", "количество сообщений"),
        ("серёзно?", "серьёзно?"),
    ] {
        let checked = checker.check_with_options(text, &options).unwrap();
        let plan = apply_verified_issue_replacements(text, checked.checked_issues());
        assert_eq!(plan.text(), fixed, "{text}");
        assert!(
            checker
                .check_with_options(fixed, &options)
                .unwrap()
                .issues()
                .is_empty(),
            "{fixed}"
        );
    }
}

#[test]
fn exact_word_keys_never_delete_joiners_or_edit_quoted_configurations() {
    let (checker, options) = exact_spelling();
    for text in [
        "обст'рактно",
        "обст‑рактно",
        "обст–рактно",
        "'обстрактно'",
        "необстрактно",
        "Обстрактнов",
        "Путь: `обстрактно`",
        "Ошибка в слове «обстрактно»",
        r#"{"пароль":"обстрактно", "текст": "извени, я опаздаю"}"#,
        r#"ключ='если подумать обстрактно'"#,
        r#"key: "я обстрактно""#,
        r#"msg="внутри \"обстрактно\" ещё текст""#,
        "сравним компанию и кампанию",
        "хочу примерить куртку и примирить друзей",
    ] {
        let checked = checker.check_with_options(text, &options).unwrap();
        assert!(
            checked.issues().is_empty(),
            "{text}: {:?}",
            checked.issues()
        );
    }
    let text = r#"до msg="обстрактно" и после обстрактно"#;
    let checked = checker.check_with_options(text, &options).unwrap();
    assert_eq!(checked.issues().len(), 1);
    assert_eq!(
        checked.issues()[0].span.start,
        text.rfind("обстрактно").unwrap()
    );
}

#[test]
fn a_curated_extra_consonant_needs_review_even_in_a_mixed_batch() {
    let (checker, options) = exact_spelling();
    for (text, auto, manual) in [
        (
            "колличество сообшений",
            "колличество сообщений",
            "количество сообщений",
        ),
        ("Адресс", "Адресс", "Адрес"),
        ("ДИЛЛЕР", "ДИЛЛЕР", "ДИЛЕР"),
        ("рассчёт", "рассчёт", "расчёт"),
    ] {
        let checked = checker.check_with_options(text, &options).unwrap();
        let issue = &checked.issues()[0];
        let proof = issue.proof.as_ref().unwrap();
        assert!(proof.is_review_only() && !proof.is_actionable(), "{text}");
        assert_eq!(
            apply_verified_issue_replacements(text, checked.checked_issues()).text(),
            auto
        );
        assert_eq!(
            apply_editor_issue_replacements(text, checked.checked_issues()).text(),
            manual
        );
    }
}
