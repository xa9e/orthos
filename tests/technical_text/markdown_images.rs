#[test]
fn standalone_markdown_image_variants_are_ignored_by_terminal_punctuation() {
    for image in [
        "![Схема [v2]](assets/diagram(v2).png)",
        r#"![Схема \[v2\]](diagram.png "Версия (v2)")"#,
        "![Схема](<assets/diagram)final.png>)",
        "![Схема][architecture]",
        "![Схема][]",
    ] {
        let complete = format!("Предложение уже завершено.\n{image}");
        let ids = rule_ids(&complete);
        assert!(
            !ids.contains("ru.punctuation.sentence_terminal"),
            "standalone image created false terminal warning for {complete}: {ids:?}"
        );

        let missing = format!("Предложение без точки\n{image}");
        let issues = checker()
            .check_with_options(&missing, &strict_options())
            .unwrap()
            .into_issues();
        assert!(
            issues
                .iter()
                .any(|issue| issue.rule_id == "ru.punctuation.sentence_terminal"),
            "standalone image hid a real missing terminal for {missing}: {issues:?}"
        );
    }
}

#[test]
fn standalone_image_tails_inside_markdown_containers_do_not_create_terminal_warnings() {
    for text in [
        "> Предложение уже завершено.\n> ![](img.png)",
        "Предложение уже завершено.\n- ![](img.png)",
        "Предложение уже завершено.\n1. ![](img.png)",
    ] {
        let ids = rule_ids(text);
        assert!(
            !ids.contains("ru.punctuation.sentence_terminal"),
            "container image tail created terminal warning for {text:?}: {ids:?}"
        );
    }
}

#[test]
fn malformed_or_annotated_image_like_tail_is_not_hidden_from_terminal_check() {
    for text in [
        "Предложение уже завершено.\n![Схема](img.png",
        "Предложение без точки\n![Схема](img.png",
        "Предложение уже завершено.\n![Схема](img.png) подпись без точки",
    ] {
        let ids = rule_ids(text);
        assert!(
            ids.contains("ru.punctuation.sentence_terminal"),
            "non-structural image-like tail hid terminal warning for {text:?}: {ids:?}"
        );
    }
}
