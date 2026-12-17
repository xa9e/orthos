fn expanded_introductory_issues(text: &str) -> Vec<orthos::Issue> {
    checker()
        .check_with_options(text, &strict_options())
        .expect("checker succeeds")
        .issues()
        .iter()
        .filter(|issue| {
            issue.rule_id == "ru.punctuation.introductory_parenthetical_punctuation_expanded"
        })
        .cloned()
        .collect()
}

#[test]
fn expanded_introductory_checks_both_medial_boundaries() {
    let issues = expanded_introductory_issues("Он например придёт завтра.");
    assert_eq!(issues.len(), 2, "issues={issues:?}");
    assert!(
        issues
            .iter()
            .all(|issue| issue.replacement.as_deref() == Some(", "))
    );
}

#[test]
fn expanded_introductory_repairs_one_missing_medial_boundary_only() {
    let missing_closing = expanded_introductory_issues("Он, например придёт завтра.");
    assert_eq!(missing_closing.len(), 1, "issues={missing_closing:?}");
    assert_eq!(missing_closing[0].replacement.as_deref(), Some(", "));

    let missing_opening = expanded_introductory_issues("Он например, придёт завтра.");
    assert_eq!(missing_opening.len(), 1, "issues={missing_opening:?}");
    assert_eq!(missing_opening[0].replacement.as_deref(), Some(", "));

    assert!(expanded_introductory_issues("Он, например, придёт завтра.").is_empty());
}

#[test]
fn expanded_introductory_checks_sentence_final_opening_boundary() {
    let issues = expanded_introductory_issues("Он придёт например.");
    assert_eq!(issues.len(), 1, "issues={issues:?}");
    assert_eq!(issues[0].replacement.as_deref(), Some(", "));
}

#[test]
fn expanded_introductory_checks_high_confidence_initial_phrases() {
    for text in [
        "По-видимому сервис работает.",
        "Во-первых проверим вход.",
        "Во-вторых сверим выход.",
        "По всей видимости сервис работает.",
    ] {
        let issues = expanded_introductory_issues(text);
        assert_eq!(issues.len(), 1, "text={text:?}, issues={issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some(", "));
    }
}

#[test]
fn expanded_introductory_repairs_only_proven_side_of_takim_obrazom() {
    let issues = expanded_introductory_issues("Мы, таким образом получаем результат.");
    assert_eq!(issues.len(), 1, "issues={issues:?}");
    assert_eq!(issues[0].replacement.as_deref(), Some(", "));
    assert!(expanded_introductory_issues("Таким образом задачи не решают.").is_empty());
    assert!(expanded_introductory_issues("Мы таким образом решаем задачу.").is_empty());
}

#[test]
fn takim_obrazom_does_not_borrow_the_subordinate_clause_comma() {
    for text in [
        "Настройте сервер таким образом, чтобы он работал без сбоев.",
        "Всё сложилось таким образом, что мы остались дома.",
        "Поступите таким образом, как мы договорились.",
        "Размести лампу таким образом, чтоб свет падал слева.",
    ] {
        let issues = expanded_introductory_issues(text);
        assert!(issues.is_empty(), "text={text:?}, issues={issues:?}");
    }

    // The parenthetical reading still needs an opening comma before a regular predicate.
    let text = "Мы таким образом, получаем результат.";
    let issues = expanded_introductory_issues(text);
    assert_eq!(issues.len(), 1, "issues={issues:?}");
    assert_eq!(issues[0].span.start, "Мы".len());
    assert_eq!(issues[0].span.end, "Мы ".len());
    assert_eq!(issues[0].replacement.as_deref(), Some(", "));
}

#[test]
fn subordinate_repair_does_not_trigger_a_second_parenthetical_fix() {
    let checker = checker();
    let options = strict_options();
    let text = "Они работали таким образом чтобы все успели.";
    let checked = checker.check_with_options(text, &options).unwrap();
    let planned = orthos::apply_verified_issue_replacements(text, checked.checked_issues());
    let fixed =
        orthos::retain_postcondition_safe_fix_closure(text, &checked, planned, |candidate| {
            checker.check_with_options(candidate, &options)
        })
        .unwrap();
    assert_eq!(
        fixed.text(),
        "Они работали таким образом, чтобы все успели."
    );
    assert_eq!(fixed.applied_count(), 1);
}

#[test]
fn expanded_introductory_distinguishes_enumerative_nakonets_from_temporal_adverb() {
    assert!(expanded_introductory_issues("Поезд наконец пришёл.").is_empty());
    assert!(
        expanded_introductory_issues("Во-первых, обсудим план. Через час поезд наконец пришёл.")
            .is_empty()
    );
    assert!(
        expanded_introductory_issues(
            "Во-первых, обсудим план. Во-вторых, назначим ответственных. Через час поезд наконец пришёл."
        )
        .is_empty()
    );
    assert!(
        expanded_introductory_issues(
            "Во-первых, обсудим план. Во-вторых, назначим ответственных. Наконец машина пришла."
        )
        .is_empty()
    );
    let issues = expanded_introductory_issues(
        "Во-первых, проверим вход. Во-вторых, сверим выход. Наконец подведём итог.",
    );
    assert_eq!(issues.len(), 1, "issues={issues:?}");
}

#[test]
fn expanded_introductory_distinguishes_predicative_veroyatno() {
    assert!(expanded_introductory_issues("Решение вероятно.").is_empty());
    let issues = expanded_introductory_issues("Он вероятно придёт завтра.");
    assert_eq!(issues.len(), 2, "issues={issues:?}");
}

#[test]
fn expanded_introductory_distinguishes_odnako_conjunction_and_parenthetical() {
    let conjunction = expanded_introductory_issues("Он ушёл, однако, она придёт.");
    assert_eq!(conjunction.len(), 1, "issues={conjunction:?}");
    assert_eq!(conjunction[0].replacement.as_deref(), Some(""));

    let missing_clause_comma = expanded_introductory_issues("Он ушёл однако она придёт.");
    assert_eq!(missing_clause_comma.len(), 1, "issues={missing_clause_comma:?}");
    assert_eq!(missing_clause_comma[0].replacement.as_deref(), Some(", "));

    let parenthetical = expanded_introductory_issues("Он однако придёт.");
    assert_eq!(parenthetical.len(), 2, "issues={parenthetical:?}");
    assert!(expanded_introductory_issues("Он, однако, придёт.").is_empty());
    assert!(expanded_introductory_issues("Однако команда продолжила работу.").is_empty());
    assert!(expanded_introductory_issues("Он ушёл и, однако, вернулся.").is_empty());
    let following_parenthetical =
        expanded_introductory_issues("Он ушёл, однако, к счастью, она придёт.");
    assert!(
        following_parenthetical.is_empty(),
        "issues={following_parenthetical:?}"
    );
}

#[test]
fn expanded_introductory_preserves_non_parenthetical_readings() {
    for text in [
        "Это безусловно правильное решение.",
        "Это было вероятно.",
        "Решение конечно.",
        "Мы получили таким образом два результата.",
        "Поезд наконец пришёл.",
        "Однако команда продолжила работу.",
    ] {
        let issues = expanded_introductory_issues(text);
        assert!(issues.is_empty(), "text={text:?}, issues={issues:?}");
    }
}

#[test]
fn expanded_introductory_does_not_repair_inside_safe_zones() {
    assert!(expanded_introductory_issues("`Он например придёт.`").is_empty());
    assert!(expanded_introductory_issues("Он сказал: «Он например придёт». ").is_empty());
}
