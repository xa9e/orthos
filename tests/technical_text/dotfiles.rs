#[test]
fn standalone_dotfiles_are_technical_but_visible_prose_stays_checkable() {
    let checker = checker();
    let options = strict_options();
    for clean in [
        "Настройки лежат в .npmrc.",
        "Секреты загружаются из .env.local.",
        "Правило записано в .gitignore и .editorconfig.",
        "Конфигурация .NET описана отдельно.",
    ] {
        let issues = checker
            .check_with_options(clean, &options)
            .unwrap()
            .into_issues();
        assert!(issues.is_empty(), "dotfile produced noise for {clean}: {issues:?}");
    }

    let dirty = checker
        .check_with_options("Файл .npmrc обновлён но сервис не перезапущен.", &options)
        .unwrap()
        .into_issues();
    assert!(dirty.iter().any(|issue| {
        issue.rule_id == "ru.punctuation.comma_before_adversative_conjunction_basic"
            && issue.replacement.as_deref() == Some(", ")
    }), "visible prose around dotfile must stay checkable: {dirty:?}");
}

#[test]
fn dotfile_shape_does_not_hide_supported_normal_punctuation() {
    let ids = rule_ids("Файл .npmrc , затем сервис перезапускается.");
    assert!(
        ids.contains("ru.punctuation.no_space_before_mark"),
        "ordinary punctuation next to a dotfile was swallowed: {ids:?}"
    );
}

#[test]
fn reviewed_dotted_references_preserve_external_punctuation() {
    let checker = checker();
    let options = strict_options();
    for (text, reference) in [
        ("Метод Promise.all возвращает массив.", "Promise.all"),
        ("Юнит backup.service завершён.", "backup.service"),
        ("Цель network-online.target достигнута.", "network-online.target"),
        ("Архив backup.tar сохранён.", "backup.tar"),
        ("Сохранили backup.tar,затем закрыли задачу.", "backup.tar"),
        ("Запустили backup.service. сервис готов.", "backup.service"),
    ] {
        let start = text.find(reference).unwrap();
        let end = start + reference.len();
        let spans = technical_spans(text, &tokenize(text));
        assert!(spans.iter().any(|s| s.span == Span::new(start, end)), "{text}: {spans:?}");
        assert!(!spans.iter().any(|s| s.span.start <= end && s.span.end > end), "{text}: {spans:?}");
        let issues = checker.check_with_options(text, &options).unwrap().into_issues();
        assert!(issues.iter().all(|i| {
            i.span.end <= start || i.span.start >= end
                || i.rule_id != "ru.punctuation.missing_space_after_mark"
        }), "{text}: {issues:?}");
    }
    // The legacy abbreviation heuristic currently suppresses the missing
    // space before an uppercase letter. Verify classification independently.
    let prose = "Сервис.Ошибка устранена.";
    let dot = prose.find('.').unwrap();
    let spans = technical_spans(prose, &tokenize(prose));
    assert!(!span_overlaps_technical(&spans, Span::new(dot, dot + 1)));
    for (text, expected, rule) in [
        ("Сохранили backup.tar,затем закрыли задачу.", "Сохранили backup.tar, затем закрыли задачу.", "ru.punctuation.missing_space_after_mark"),
        ("Проверили backup.service , затем закрыли заявку.", "Проверили backup.service, затем закрыли заявку.", "ru.punctuation.no_space_before_mark"),
        ("Запустили Promise.all. задача завершена.", "Запустили Promise.all. Задача завершена.", "ru.orthography.sentence_initial_capital"),
        ("Ошибка,сервис остановлен.", "Ошибка, сервис остановлен.", "ru.punctuation.missing_space_after_mark"),
    ] {
        let checked = checker.check_with_options(text, &options).unwrap();
        let issue = checked.issues().iter().find(|i| i.rule_id == rule)
            .unwrap_or_else(|| panic!("{text}: {:?}", checked.issues()));
        let fixed = format!("{}{}{}", &text[..issue.span.start], issue.replacement.as_deref().unwrap(), &text[issue.span.end..]);
        assert_eq!(fixed, expected, "{text}");
    }
}
