#[test]
fn markdown_structure_does_not_trigger_spacing_or_subordinator_false_positives() {
    let text = "# Что уже умеет checker\n\n  - вложенный пункт\n    - ещё один пункт\n\nУ правила должен быть хотя бы один пример.\nМаркер `что` здесь приведён как код.";
    let ids = rule_ids(text);
    assert!(!ids.contains("ru.typography.multiple_spaces"), "{ids:?}");
    assert!(!ids.contains("ru.punctuation.comma_before_subordinator_basic"), "{ids:?}");

    let dirty = rule_ids("Я знаю что сервис работает.");
    assert!(dirty.contains("ru.punctuation.comma_before_subordinator_basic"));
}

#[test]
fn apostrophe_can_explicitly_separate_latin_term_and_cyrillic_ending() {
    let ids = rule_ids("В документации описаны safe-zone'ы и README'ы.");
    assert!(!ids.contains("ru.orthography.mixed_alphabet_word"), "{ids:?}");
}

#[test]
fn bare_unicode_domains_and_simple_markdown_filenames_are_technical() {
    let text = "Источник: Грамота.ру: В. В. Лопатин. См. [руководство](EVALUATION_WORKFLOWS.ru.md).";
    let tokens = orthos::text::tokenize(text);
    let spans = orthos::technical::technical_spans(text, &tokens);
    let domain_start = text.find("Грамота.ру").unwrap();
    let domain_dot = domain_start + "Грамота".len();
    assert!(
        orthos::technical::offset_in_technical(&spans, domain_dot),
        "bare Unicode domain was not classified as technical: {spans:?}"
    );
    let ids = rule_ids(text);
    assert!(
        !ids.contains("ru.punctuation.missing_space_after_mark"),
        "unexpected missing-space diagnostic: {ids:?}"
    );
}

#[test]
fn fenced_code_with_russian_errors_is_protected_but_neighboring_prose_is_checked() {
    let checker = checker();
    let options = strict_options();
    let text = r#"# Схема

```text
Красивый машина.
Я незнаю почему.
Согласно приказа встреча перенесена.
сто двадцать два дома
^ управляет
```

Я незнаю, почему сервис упал.
"#;
    let issues = checker
        .check_with_options(text, &options)
        .unwrap()
        .into_issues();
    let ids = issues
        .iter()
        .map(|issue| issue.rule_id.as_str())
        .collect::<BTreeSet<_>>();
    assert!(ids.contains("ru.orthography.ne_common_confusables"), "{ids:?}");
    assert_eq!(
        issues
            .iter()
            .filter(|issue| issue.rule_id == "ru.orthography.ne_common_confusables")
            .count(),
        1,
        "only neighboring prose should trigger не: {issues:?}"
    );
    assert!(!ids.contains("ru.grammar.nominal_group_modifier_agreement_basic"), "{ids:?}");
    assert!(!ids.contains("ru.grammar.preposition_government_basic"), "{ids:?}");
    assert!(!ids.contains("ru.grammar.verb_government_basic"), "{ids:?}");
}

#[test]
fn markdown_document_style_inventory_ignores_plain_short_lines_and_fenced_code() {
    let text = r#"# Проект

**Русский** | [English](README.md)

Короткая строка без точки

```text
ещё одна короткая строка
# не настоящий заголовок
```

## Что дальше?

Обычный абзац завершён.
"#;
    let ids = rule_ids(text);
    assert!(
        !ids.contains("ru.style.document_style_consistency_seed"),
        "unexpected document-style diagnostic: {ids:?}"
    );
}

#[test]
fn multiword_subordinator_focus_particles_take_comma_before_the_whole_block() {
    let checker = checker();
    let options = strict_options();
    for clean in [
        "Детектор работает, только если условие выполнено.",
        "Это верно, даже если сервис недоступен.",
        "Правило действует: лишь если доказан контекст.",
        "Он оставляет винительный только если:",
        "Он оставляет винительный только\nесли:",
    ] {
        let issues = checker.check_with_options(clean, &options).unwrap().into_issues();
        assert!(
            !issues.iter().any(|issue| issue.rule_id == "ru.punctuation.comma_before_subordinator_basic"),
            "unexpected subordinator comma for {clean}: {issues:?}"
        );
    }

    for (dirty, expected) in [
        ("Детектор работает только если условие выполнено.", "Детектор работает, только если условие выполнено."),
        ("Это верно даже если сервис недоступен.", "Это верно, даже если сервис недоступен."),
    ] {
        let checked = checker.check_with_options(dirty, &options).unwrap();
        let issue = checked
            .issues()
            .iter()
            .find(|issue| issue.rule_id == "ru.punctuation.comma_before_subordinator_basic")
            .expect("missing multiword-subordinator comma");
        assert_eq!(issue.replacement.as_deref(), Some(", "));
        let fixed = apply_verified_issue_replacements(dirty, checked.checked_issues());
        assert_eq!(fixed.text(), expected);
    }
}


#[test]
fn sentence_initial_subordinators_do_not_request_a_leading_comma() {
    for clean in [
        "Если сервис недоступен, используйте fallback.",
        "Чтобы прочитать STDIN, не указывайте путь.",
        "Хотя API медленный, он отвечает.",
    ] {
        let ids = rule_ids(clean);
        assert!(
            !ids.contains("ru.punctuation.comma_before_subordinator_basic"),
            "unexpected leading comma for {clean}: {ids:?}"
        );
    }
    let dirty = rule_ids("Я знаю что сервис работает.");
    assert!(dirty.contains("ru.punctuation.comma_before_subordinator_basic"));
}


#[test]
fn markdown_front_matter_is_opaque_but_neighboring_prose_is_checked() {
    let checker = checker();
    let options = strict_options();
    for delimiter in ["---", "+++"] {
        let text = format!(
            "{delimiter}\ntitle: технический runbook\ndescription: сервис работает но медленно\nowner: platform-team\n{delimiter}\n\n# Runbook\n\nЯ незнаю, почему сервис упал.\n"
        );
        let issues = checker
            .check_with_options(&text, &options)
            .unwrap()
            .into_issues();
        assert_eq!(
            issues
                .iter()
                .filter(|issue| issue.rule_id == "ru.orthography.ne_common_confusables")
                .count(),
            1,
            "neighboring prose must still be checked: {issues:?}"
        );
        assert!(
            issues.iter().all(|issue| issue.span.start > text.find("# Runbook").unwrap()),
            "front matter leaked into diagnostics: {issues:?}"
        );
    }
}


#[test]
fn markdown_html_comments_are_opaque_but_visible_prose_is_checked() {
    let checker = checker();
    let options = strict_options();
    let text = "# Документ\n\n<!--\nсервис работает но медленно\nя незнаю почему\n-->\n\nЯ незнаю, почему сервис упал.\n";
    let issues = checker
        .check_with_options(text, &options)
        .unwrap()
        .into_issues();
    assert_eq!(
        issues
            .iter()
            .filter(|issue| issue.rule_id == "ru.orthography.ne_common_confusables")
            .count(),
        1,
        "only visible prose should be checked: {issues:?}"
    );
    assert!(
        issues.iter().all(|issue| issue.span.start > text.find("-->").unwrap()),
        "HTML comment leaked into diagnostics: {issues:?}"
    );
}


#[test]
fn visible_blockquote_prose_keeps_punctuation_checks_and_quote_safety() {
    let checker = checker();
    let options = strict_options();
    let issues = checker
        .check_with_options("> API отвечает но база недоступна.", &options)
        .unwrap()
        .into_issues();
    assert!(issues.iter().any(|issue| {
        issue.rule_id == "ru.punctuation.comma_before_adversative_conjunction_basic"
            && issue.replacement.as_deref() == Some(", ")
    }), "missing visible blockquote punctuation: {issues:?}");

    let quoted = checker
        .check_with_options("> Он сказал «API отвечает но база недоступна».", &options)
        .unwrap()
        .into_issues();
    assert!(
        !quoted.iter().any(|issue| {
            issue.rule_id == "ru.punctuation.comma_before_adversative_conjunction_basic"
        }),
        "quoted blockquote content lost punctuation safe-zone: {quoted:?}"
    );
}


#[test]
fn predicative_multiword_subordinators_are_atomic_and_require_two_predicates() {
    let checker = checker();
    let options = strict_options();
    for (dirty, clean) in [
        (
            "Сервис упал потому что база недоступна.",
            "Сервис упал, потому что база недоступна.",
        ),
        (
            "API не отвечает так что включите fallback.",
            "API не отвечает, так что включите fallback.",
        ),
    ] {
        let checked = checker.check_with_options(dirty, &options).unwrap();
        let has_strong_proof = checked.issues().iter().any(|issue| {
            issue.rule_id == "ru.punctuation.comma_before_subordinator_basic"
                && issue.proof.as_ref().is_some_and(|proof| {
                    proof.confidence() == orthos::SyntaxConfidence::Strong.into()
                })
        });
        assert!(
            has_strong_proof,
            "missing strong multiword-subordinator proof: {dirty}: {:?}",
            checked.issues()
        );
        let planned = apply_verified_issue_replacements(dirty, checked.checked_issues());
        assert_eq!(planned.text(), clean);
    }

    for clean in [
        "API не отвечает, так что включите fallback.",
        "Так что включите fallback.",
        "Словосочетание потому что входит в список союзов.",
    ] {
        let issues = checker
            .check_with_options(clean, &options)
            .unwrap()
            .into_issues();
        assert!(
            !issues.iter().any(|issue| {
                issue.rule_id == "ru.punctuation.comma_before_subordinator_basic"
            }),
            "multiword subordinator false positive for {clean}: {issues:?}"
        );
    }
}
