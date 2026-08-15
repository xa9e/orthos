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
