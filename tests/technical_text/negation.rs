#[test]
fn model_backed_negation_rules_ignore_code_but_check_neighboring_prose() {
    let checker = checker();
    let options = strict_options();
    let protected = r#"
Inline `Неправда, а ложь.` и `Непрочитанная до конца книга`.

```text
Негромко, а тихо.
Непрочитанная до конца книга.
```
"#;
    let issues = checker
        .check_with_options(protected, &options)
        .unwrap()
        .into_issues();
    for rule_id in [
        "ru.orthography.ne_opposition_nouns_adjectives_adverbs",
        "ru.orthography.ne_participle_dependent_word",
    ] {
        assert!(
            issues.iter().all(|issue| issue.rule_id != rule_id),
            "technical code leaked into {rule_id}: {issues:?}"
        );
    }

    let prose = "Неправда, а ложь. Непрочитанная до конца книга лежала на столе.";
    let prose_issues = checker
        .check_with_options(prose, &options)
        .unwrap()
        .into_issues();
    for rule_id in [
        "ru.orthography.ne_opposition_nouns_adjectives_adverbs",
        "ru.orthography.ne_participle_dependent_word",
    ] {
        assert!(
            prose_issues.iter().any(|issue| issue.rule_id == rule_id),
            "visible prose did not trigger {rule_id}: {prose_issues:?}"
        );
    }
}
