#[test]
fn markdown_technical_destinations_and_headings_are_quiet() {
    let ids = rule_ids(
        "# API и доставка событий\n\nПодробности в [документации](https://example.com/api/v1/events?format=json).",
    );
    assert!(
        !ids.contains("ru.punctuation.missing_space_after_mark"),
        "{ids:?}"
    );
    assert!(!ids.contains("ru.punctuation.sentence_terminal"), "{ids:?}");
}

#[test]
fn markdown_heading_does_not_require_terminal_punctuation() {
    let ids = rule_ids("# API и доставка событий");
    assert!(!ids.contains("ru.punctuation.sentence_terminal"), "{ids:?}");
}

#[test]
fn sre_metric_identifiers_and_mixed_ordered_unordered_lists_are_quiet() {
    let text = "# Метрики\n\n- API отвечает.\n- База отвечает.\n\n1. p95 latency снижается.\n2. requestId сохраняется.";
    let ids = rule_ids(text);
    assert!(
        !ids.contains("ru.orthography.sentence_initial_capital"),
        "{ids:?}"
    );
    assert!(
        !ids.contains("ru.style.document_style_consistency_seed"),
        "{ids:?}"
    );
}

#[test]
fn adversative_comma_works_after_slash_based_technical_atom() {
    let checker = checker();
    let issues = checker
        .check_with_options("Выбираем HTTP/2 но HTTP/1.1 оставляем.", &strict_options())
        .unwrap()
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.punctuation.comma_before_adversative_conjunction_basic")
        .expect("missing comma after technical atom");
    assert_eq!(issue.replacement.as_deref(), Some(", "));
}

#[test]
fn adversative_a_requires_predicates_on_both_sides() {
    let checker = checker();
    let options = strict_options();
    let issues = checker
        .check_with_options(
            "Сервис ходит через HTTP API а воркеры читают очередь.",
            &options,
        )
        .unwrap()
        .into_issues();
    assert!(issues.iter().any(|issue| {
        issue.rule_id == "ru.punctuation.comma_before_adversative_conjunction_basic"
            && issue.replacement.as_deref() == Some(", ")
    }));

    for clean in [
        "Это не сервер, а клиент.",
        "От а до я перечислены все буквы.",
        "В документации обсуждается союз а как отдельный пример.",
    ] {
        let ids = rule_ids(clean);
        assert!(
            ids.is_empty(),
            "unexpected diagnostics for clean control {clean}: {ids:?}"
        );
    }
}

#[test]
fn markdown_fragments_do_not_trigger_sentence_capitalization_but_plain_prose_does() {
    for clean in [
        "# заголовок раздела",
        "- первый пункт",
        "1. первый шаг",
        "> примечание для оператора",
        "| параметр | значение |",
    ] {
        let ids = rule_ids(clean);
        assert!(
            !ids.contains("ru.orthography.sentence_initial_capital"),
            "unexpected capitalization diagnostic for {clean}: {ids:?}"
        );
    }
    let ids = rule_ids("обычное предложение должно начинаться с прописной.");
    assert!(ids.contains("ru.orthography.sentence_initial_capital"));
}

#[test]
fn markdown_fragment_endings_do_not_require_sentence_terminal() {
    for clean in [
        "1. первый шаг деплоя",
        "> примечание для оператора",
        "- первый пункт",
        "| параметр | значение |",
        "Обычный абзац завершён.\n\n- финальный пункт списка",
    ] {
        let ids = rule_ids(clean);
        assert!(
            !ids.contains("ru.punctuation.sentence_terminal"),
            "unexpected sentence-terminal diagnostic for {clean}: {ids:?}"
        );
    }
}

#[test]
fn trailing_standalone_markdown_images_do_not_hide_or_create_sentence_terminal_issues() {
    let punctuated = "Какой-то Markdown-текст, и какой-то код: `code`, а потом картинка и конец текста.\n![](V01-01.png)";
    let ids = rule_ids(punctuated);
    assert!(!ids.contains("ru.punctuation.sentence_terminal"), "{ids:?}");

    for clean in [
        "Текст завершён.\n\n![Схема](assets/diagram(v2).png)",
        "![](V01-01.png)",
        "Текст завершён.\n![](one.png)\n![](two.png)",
        "Текст завершён.\n![Схема][architecture]",
        "Текст завершён.\n![Схема][]",
    ] {
        let ids = rule_ids(clean);
        assert!(!ids.contains("ru.punctuation.sentence_terminal"), "{clean}: {ids:?}");
    }

    let checker = checker();
    let inline = checker
        .check_with_options("Текст без точки ![](V01-01.png)", &strict_options())
        .unwrap()
        .into_issues();
    assert!(inline.iter().any(|issue| issue.rule_id == "ru.punctuation.sentence_terminal"));

    let issues = checker
        .check_with_options(
            "Текст без точки\n![](V01-01.png)",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.punctuation.sentence_terminal")
        .expect("missing terminal before a trailing image must still be reported");
    assert_eq!(issue.start.line, 1);
    assert_eq!(issue.replacement.as_deref(), Some("."));
}

#[test]
fn markdown_list_continuation_indentation_is_structural_not_prose_spacing() {
    let text = "1. морфология сохраняет признаки и\n   передаёт их следующему слою;\n2. синтаксис строит факты.\n\n- родительное зависимое можно пропустить, если вершина\n  — единственный совместимый антецедент.";
    let ids = rule_ids(text);
    assert!(!ids.contains("ru.typography.multiple_spaces"), "{ids:?}");
    assert!(
        !ids.contains("ru.orthography.sentence_initial_capital"),
        "{ids:?}"
    );
}

#[test]
fn trailing_markdown_structure_preserves_previous_prose_terminal_check() {
    for tail in [
        "# Заголовок",
        "- пункт",
        "> цитата",
        "![Схема](V01-01.png)",
        "[image]: V01-01.png",
        "```text\ncode fragment\n```",
        "Подзаголовок\n---",
    ] {
        let complete = format!("Текст завершён.\n{tail}");
        let ids = rule_ids(&complete);
        assert!(!ids.contains("ru.punctuation.sentence_terminal"), "{complete}: {ids:?}");

        let missing = format!("Текст без точки\n{tail}");
        let checker = checker();
        let issues = checker
            .check_with_options(&missing, &strict_options())
            .unwrap()
            .into_issues();
        let issue = issues
            .iter()
            .find(|issue| issue.rule_id == "ru.punctuation.sentence_terminal")
            .unwrap_or_else(|| panic!("missing terminal issue for {missing:?}: {issues:?}"));
        assert_eq!(issue.start.line, 1, "{missing}");

        let ids = rule_ids(tail);
        assert!(!ids.contains("ru.punctuation.sentence_terminal"), "{tail}: {ids:?}");
    }

    let ids = rule_ids("Выполните:\n- первый пункт");
    assert!(!ids.contains("ru.punctuation.sentence_terminal"), "{ids:?}");
    let ids = rule_ids("Выполните:");
    assert!(ids.contains("ru.punctuation.sentence_terminal"), "{ids:?}");
}

#[test]
fn markdown_indented_code_task_boxes_and_changelog_headings_are_quiet() {
    let text = r#"# Runbook

    curl -fsS http://localhost:8080/healthz
    kubectl get pods -n production

- [ ] проверить API
- [x] проверить Redis

## [2.4.0] - 2026-08-13

SEV-2 описан в runbook. SEV-1 требует escalation.
"#;
    let ids = rule_ids(text);
    for forbidden in [
        "ru.typography.multiple_spaces",
        "ru.typography.space_after_opening_punctuation",
        "ru.typography.hyphen_instead_of_dash",
        "ru.style.document_abbreviation_first_mention_seed",
    ] {
        assert!(!ids.contains(forbidden), "unexpected {forbidden}: {ids:?}");
    }
}

#[test]
fn realistic_engineering_markdown_documents_are_quiet() {
    for (name, text) in [
        (
            "ADR",
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/fixtures/practical/realistic_adr.md")),
        ),
        (
            "runbook",
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/fixtures/practical/realistic_runbook.md")),
        ),
        (
            "changelog",
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/fixtures/practical/realistic_changelog.md")),
        ),
    ] {
        let ids = rule_ids(text);
        assert!(ids.is_empty(), "unexpected diagnostics in {name}: {ids:?}");
    }
}

#[test]
fn indented_code_with_cyrillic_comments_is_fully_protected() {
    let text = "# Runbook\n\n    echo \"два новых баг\"   # это код, его не исправляем\n";
    let ids = rule_ids(text);
    assert!(ids.is_empty(), "code block leaked into prose checks: {ids:?}");

    let checker = checker();
    let options = strict_options();
    let checked = checker.check_with_options(text, &options).unwrap();
    let planned = apply_verified_issue_replacements(text, checked.checked_issues());
    assert_eq!(planned.text(), text);
}

#[test]
fn clause_punctuation_still_works_inside_markdown_checklist_items() {
    let checker = checker();
    let options = strict_options();
    let text = "- [ ] сервис отвечает и воркер читает очередь.";
    let issues = checker.check_with_options(text, &options).unwrap().into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.punctuation.comma_between_compound_sentence_parts")
        .expect("compound-clause comma inside checklist item");
    assert_eq!(issue.replacement.as_deref(), Some(", "));
}

#[test]
fn markdown_definition_bodies_are_structural_fragments() {
    let ids = rule_ids("`default`\n: только консервативные реализованные проверки");
    assert!(!ids.contains("ru.orthography.sentence_initial_capital"), "{ids:?}");
    assert!(!ids.contains("ru.punctuation.sentence_terminal"), "{ids:?}");
}

#[test]
fn wrapped_markdown_link_label_does_not_trigger_sentence_initial_capital() {
    let checker = checker();
    let text = "Подробности есть в каталоге и\n[документации](docs/guide.md).";
    let result = checker
        .check_with_options(text, &strict_options())
        .expect("check wrapped markdown link");
    let ids = result
        .issues()
        .iter()
        .map(|issue| issue.rule_id.as_str())
        .collect::<std::collections::HashSet<_>>();
    assert!(
        !ids.contains("ru.orthography.sentence_initial_capital"),
        "{ids:?}"
    );
}
