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
        "ru.orthography.ne_short_participle_expanded",
        "ru.orthography.ne_participle_dependent_word_expanded",
        "ru.orthography.ne_participle_opposition_expanded",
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

#[test]
fn expanded_negation_rules_ignore_identifiers_and_cli_flags() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "проверен\tпроверить\tPRTS\tgender=masc|number=sing|adj_form=short|tense=past|voice=pass\n\
         непроверен\tпроверить\tPRTS\tgender=masc|number=sing|adj_form=short|tense=past|voice=pass\n\
         принятый\tпринять\tPRTF\tgender=masc|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
         отклонённый\tотклонить\tPRTF\tgender=masc|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
         проект\tпроект\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
    );
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let options = strict_options();
    for text in [
        "Передайте --state=непроверен без нормализации.",
        "Идентификатор непроверен_state сохраняется как есть.",
        "Не переписывайте --непринятый, а отклонённый проект в примере CLI.",
    ] {
        let issues = checker
            .check_with_options(text, &options)
            .unwrap()
            .into_issues();
        for rule_id in [
            "ru.orthography.ne_short_participle_expanded",
            "ru.orthography.ne_participle_dependent_word_expanded",
            "ru.orthography.ne_participle_opposition_expanded",
        ] {
            assert!(
                issues.iter().all(|issue| issue.rule_id != rule_id),
                "technical identifier/flag leaked into {rule_id} for {text}: {issues:?}"
            );
        }
    }
}
