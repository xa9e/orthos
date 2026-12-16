use orthos::{CheckOptions, Checker, Corpus, Profile, apply_verified_issue_replacements};
use serde_json::Value;
use std::path::PathBuf;

const OPEN: &str = "ru.punctuation.comma_before_subordinator_basic";
const INITIAL: &str = "ru.punctuation.initial_subordinate_clause_comma";

#[test]
fn subordinate_boundaries_produce_exact_edits_and_preserve_controls() {
    let checker = Checker::new(
        Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap(),
    );
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    for line in
        include_str!("../testdata/fixtures/eval/practical_subordinate_boundaries.jsonl").lines()
    {
        let row: Value = serde_json::from_str(line).unwrap();
        let text = row["input"].as_str().unwrap();
        let corrected = row["correction"].as_str().unwrap();
        let issues = checker
            .check_with_options(text, &options)
            .unwrap()
            .into_issues();
        let relevant = issues
            .iter()
            .filter(|issue| matches!(issue.rule_id.as_str(), OPEN | INITIAL))
            .collect::<Vec<_>>();
        if text == corrected {
            assert!(relevant.is_empty(), "{text}: {relevant:?}");
            continue;
        }
        let rule = row["expectations"]["input_must_trigger"][0]
            .as_str()
            .unwrap();
        assert_eq!(relevant.len(), 1, "{text}: {issues:?}");
        let issue = relevant[0];
        assert_eq!(issue.rule_id.as_str(), rule, "{text}");
        assert_eq!(
            format!(
                "{}{}{}",
                &text[..issue.span.start],
                issue.replacement.as_deref().unwrap(),
                &text[issue.span.end..]
            ),
            corrected,
            "{text}"
        );
        assert!(
            issue.proof.as_ref().is_some_and(|p| p.is_actionable()),
            "{text}"
        );
        let issues = checker
            .check_with_options(corrected, &options)
            .unwrap()
            .into_issues();
        assert!(
            !issues
                .iter()
                .any(|issue| matches!(issue.rule_id.as_str(), OPEN | INITIAL)),
            "{corrected}: {issues:?}"
        );
    }
}

#[test]
fn punctuation_repair_subsumes_spacing_normalization_and_is_idempotent() {
    let checker = Checker::new(
        Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap(),
    );
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    for (text, expected) in [
        ("Я знаю  что он придёт.", "Я знаю, что он придёт."),
        (
            "Если сеть работает  новая система отвечает.",
            "Если сеть работает, новая система отвечает.",
        ),
        ("Я знаю   что он придёт.", "Я знаю, что он придёт."),
    ] {
        let checked = checker.check_with_options(text, &options).unwrap();
        let fixed = apply_verified_issue_replacements(text, checked.checked_issues());
        assert_eq!(fixed.text(), expected, "{text}");
        assert_eq!(fixed.applied().len(), 1, "{text}");
        let checked = checker.check_with_options(fixed.text(), &options).unwrap();
        let second = apply_verified_issue_replacements(fixed.text(), checked.checked_issues());
        assert_eq!(second.text(), expected);
        assert!(second.applied().is_empty());
    }
}

#[test]
fn concessive_boundaries_require_proven_roles_and_protect_foreign_text() {
    use orthos::MorphLexicon;
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let lexicon = MorphLexicon::parse_tsv(concat!(
        "сервер\tсервер\tNOUN\tmasc|sing|nomn|inan\n",
        "сервер\tсервер\tNOUN\tmasc|sing|accs|inan\n",
        "узел\tузел\tNOUN\tmasc|sing|nomn|inan\n",
        "узел\tузел\tNOUN\tmasc|sing|accs|inan\n",
        "работает\tработать\tVERB\tVERB|intr|sing|3per|pres|indc\n",
        "проходит\tпроходить\tVERB\tVERB|intr|sing|3per|pres|indc\n",
        "проходит\tпроходить\tVERB\tVERB|tran|sing|3per|pres|indc\n",
        "исключают\tисключать\tVERB\tVERB|tran|plur|3per|pres|indc\n",
    ));
    let checker = Checker::with_morph_lexicon(corpus, lexicon);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    const RULE: &str = "ru.punctuation.initial_strong_subordinate_clause_comma_expanded";
    for (marker, subject) in [
        ("Несмотря на то что", "сервер"),
        ("Несмотря на то что", "health check"),
        ("Несмотря на то что", "load balancer"),
        ("Поскольку", "сервер"),
        ("Хотя", "сервер"),
        ("Так как", "сервер"),
    ] {
        let text = format!("{marker} {subject} работает узел исключают.");
        let expected = format!("{marker} {subject} работает, узел исключают.");
        let checked = checker.check_with_options(&text, &options).unwrap();
        let issues = checked
            .issues()
            .iter()
            .filter(|i| i.rule_id == RULE)
            .collect::<Vec<_>>();
        assert_eq!(issues.len(), 1, "{text}: {:?}", checked.issues());
        let issue = issues[0];
        assert_eq!(
            format!(
                "{}{}{}",
                &text[..issue.span.start],
                issue.replacement.as_deref().unwrap(),
                &text[issue.span.end..]
            ),
            expected
        );
        assert!(issue.proof.as_ref().is_some_and(|p| p.is_actionable()));
        let fixed = apply_verified_issue_replacements(&text, checked.checked_issues());
        assert_eq!(fixed.text(), expected);
        assert!(
            !checker
                .check_with_options(&expected, &options)
                .unwrap()
                .issues()
                .iter()
                .any(|i| i.rule_id == RULE)
        );
    }
    for text in [
        "Несмотря на то что health check проходит узел исключают.",
        "Несмотря на то что of course работает узел исключают.",
        "Несмотря на то что `health check` работает узел исключают.",
        "Несмотря на то что health\ncheck работает узел исключают.",
        "Несмотря на то что сервер работает, узел исключают.",
        "Несмотря на то что сервер работает узел, исключают.",
        "Поскольку сервер работает, узел исключают.",
        "Хотя сервер работает, узел исключают.",
        "Так как сервер работает, узел исключают.",
        "Поскольку health check работает узел исключают.",
        "Поскольку сервер проходит узел исключают.",
        "Хотя сервер работает узел, исключают.",
        "Поскольку сервер работает\nузел исключают.",
    ] {
        let checked = checker.check_with_options(text, &options).unwrap();
        assert!(
            !checked.issues().iter().any(|i| i.rule_id == RULE),
            "{text}: {:?}",
            checked.issues()
        );
    }
}

#[test]
fn native_homonyms_and_embedded_complements_preserve_clause_boundaries() {
    use orthos::MorphLexicon;
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let morph = MorphLexicon::parse_tsv(concat!(
        "если\tесли\tCONJ\tindecl\n",
        "когда\tкогда\tCONJ\tindecl\n",
        "что\tчто\tCONJ\tindecl\n",
        "то\tто\tCONJ\tindecl\n",
        "сеть\tсеть\tNOUN\tfemn|sing|nomn|inan\n",
        "работает\tработать\tVERB\tVERB|sing|3per|pres|intr|indc\n",
        "новое\tновое\tNOUN\tneut|sing|nomn|inan\n",
        "новое\tновый\tADJ\tneut|sing|nomn|adj_form=full\n",
        "письмо\tписьмо\tNOUN\tneut|sing|nomn|inan\n",
        "придёт\tприйти\tVERB\tVERB|sing|3per|futr|intr|indc\n",
        "воркер\tворкер\tNOUN\tmasc|sing|nomn|anim\n",
        "замечает\tзамечать\tVERB\tVERB|sing|3per|pres|tran|indc\n",
        "очередь\tочередь\tNOUN\tfemn|sing|nomn|inan\n",
        "переполнена\tпереполнить\tPRTS\tfemn|sing|PRTS|past|pssv\n",
        "он\tон\tNPRO\tmasc|sing|nomn|3per\n",
        "снижает\tснижать\tVERB\tVERB|sing|3per|pres|tran|indc\n",
    ));
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    for (text, expected) in [
        (
            "Если сеть работает то новое письмо придёт.",
            "Если сеть работает, то новое письмо придёт.",
        ),
        (
            "Когда воркер замечает, что очередь переполнена он снижает нагрузку.",
            "Когда воркер замечает, что очередь переполнена, он снижает нагрузку.",
        ),
    ] {
        let checked = checker.check_with_options(text, &options).unwrap();
        let relevant = checked
            .issues()
            .iter()
            .filter(|i| i.rule_id == INITIAL)
            .collect::<Vec<_>>();
        assert_eq!(relevant.len(), 1, "{text}: {:?}", checked.issues());
        let issue = relevant[0];
        assert_eq!(
            format!(
                "{}{}{}",
                &text[..issue.span.start],
                issue.replacement.as_deref().unwrap(),
                &text[issue.span.end..]
            ),
            expected
        );
        let fixed = apply_verified_issue_replacements(text, checked.checked_issues());
        assert_eq!(fixed.text(), expected);
        assert!(
            !checker
                .check_with_options(expected, &options)
                .unwrap()
                .issues()
                .iter()
                .any(|i| i.rule_id == INITIAL)
        );
    }
    for text in [
        "Когда воркер замечает, что очередь переполнена.",
        "Когда воркер замечает, что очередь переполнена и он снижает нагрузку.",
        "Когда воркер замечает, что очередь переполнена\nон снижает нагрузку.",
        "Если сеть работает, то новое письмо придёт.",
    ] {
        assert!(
            !checker
                .check_with_options(text, &options)
                .unwrap()
                .issues()
                .iter()
                .any(|i| i.rule_id == INITIAL),
            "{text}"
        );
    }
}

#[test]
fn compound_initial_subordinators_require_proven_predicates_and_keep_split_controls() {
    use orthos::MorphLexicon;
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let morph = MorphLexicon::parse_tsv(concat!(
        "дождь\tдождь\tNOUN\tmasc|sing|nomn|inan\n",
        "закончится\tзакончиться\tVERB\tVERB|intr|sing|3per|futr|indc\n",
        "поезд\tпоезд\tNOUN\tmasc|sing|nomn|inan\n",
        "отправится\tотправиться\tVERB\tVERB|intr|sing|3per|futr|indc\n",
        "остановился\tостановиться\tVERB\tVERB|intr|masc|sing|past|indc\n",
        "пассажиры\tпассажир\tNOUN\tmasc|plur|nomn|anim\n",
        "вышли\tвыйти\tVERB\tVERB|intr|plur|past|indc\n",
        "вышли\tвыслать\tVERB\tVERB|tran|sing|2per|impr\n",
        "сеть\tсеть\tNOUN\tfemn|sing|nomn|inan\n",
        "работает\tработать\tVERB\tVERB|intr|sing|3per|pres|indc\n",
        "система\tсистема\tNOUN\tfemn|sing|nomn|inan\n",
        "отвечает\tотвечать\tVERB\tVERB|intr|sing|3per|pres|indc\n",
        "схема\tсхема\tNOUN\tfemn|sing|nomn|inan\n",
        "изменилась\tизмениться\tVERB\tVERB|intr|femn|sing|past|indc\n",
        "то\tто\tCONJ\tindecl\n",
    ));
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    const RULE: &str = "ru.punctuation.initial_strong_subordinate_clause_comma_expanded";
    for line in
        include_str!("../testdata/fixtures/eval/practical_compound_initial_boundaries.jsonl")
            .lines()
    {
        let row: Value = serde_json::from_str(line).unwrap();
        let text = row["input"].as_str().unwrap();
        let expected = row["correction"].as_str().unwrap();
        let checked = checker.check_with_options(text, &options).unwrap();
        let relevant = checked
            .issues()
            .iter()
            .filter(|i| i.rule_id == RULE)
            .collect::<Vec<_>>();
        if text == expected {
            assert!(relevant.is_empty(), "{text}: {:?}", checked.issues());
            continue;
        }
        assert_eq!(relevant.len(), 1, "{text}: {:?}", checked.issues());
        let issue = relevant[0];
        assert!(issue.proof.as_ref().is_some_and(|p| p.is_actionable()));
        assert_eq!(
            apply_verified_issue_replacements(text, checked.checked_issues()).text(),
            expected,
            "{text}"
        );
    }
    const CAPITAL: &str = "ru.orthography.sentence_initial_capital";
    for (text, expected) in [
        ("После того как дождь закончится\nпоезд отправится.", false),
        ("В случае\nесли сеть работает, система отвечает.", false),
        (
            "После того\r\nкак дождь закончится, поезд отправится.",
            false,
        ),
        ("После того как дождь закончится.\nпоезд отправится.", true),
        ("После того как дождь закончится\n\nпоезд отправится.", true),
        (
            "После того как дождь закончится, поезд отправится\nсистема отвечает.",
            true,
        ),
        ("Первая строка\nсистема отвечает.", true),
        ("В случае\n\nесли сеть работает, система отвечает.", true),
    ] {
        let checked = checker.check_with_options(text, &options).unwrap();
        assert_eq!(
            checked.issues().iter().any(|i| i.rule_id == CAPITAL),
            expected,
            "{text}: {:?}",
            checked.issues()
        );
    }
}

#[test]
fn initial_boundary_does_not_split_predicate_negation() {
    use orthos::MorphLexicon;
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let morph = MorphLexicon::parse_tsv(concat!(
        "хотя\tхотя\tCONJ\tindecl\n",
        "сеть\tсеть\tNOUN\tfemn|sing|nomn|inan\n",
        "работает\tработать\tVERB\tVERB|sing|3per|pres|intr|indc\n",
        "не\tне\tPRCL\t\n",
        "отвечает\tотвечать\tVERB\tVERB|sing|3per|pres|intr|indc\n",
        "сервер\tсервер\tNOUN\tmasc|sing|nomn|inan\n",
        "получает\tполучать\tVERB\tVERB|sing|3per|pres|tran|indc\n",
        "трафик\tтрафик\tNOUN\tmasc|sing|nomn|inan\n",
        "трафик\tтрафик\tNOUN\tmasc|sing|accs|inan\n",
    ));
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    const RULE: &str = "ru.punctuation.initial_strong_subordinate_clause_comma_expanded";
    let text = "Хотя сеть работает не отвечает сервер.";
    let corrected = "Хотя сеть работает, не отвечает сервер.";
    let checked = checker.check_with_options(text, &options).unwrap();
    let issues = checked
        .issues()
        .iter()
        .filter(|i| i.rule_id == RULE)
        .collect::<Vec<_>>();
    assert_eq!(issues.len(), 1, "{:?}", checked.issues());
    let issue = issues[0];
    assert_eq!(
        format!(
            "{}{}{}",
            &text[..issue.span.start],
            issue.replacement.as_deref().unwrap(),
            &text[issue.span.end..]
        ),
        corrected
    );

    for text in [
        corrected,
        "Хотя сеть работает, Pod не получает трафик.",
        "Хотя сеть работает Pod не получает трафик.",
        "Хотя сеть работает, сервер не отвечает.",
    ] {
        let checked = checker.check_with_options(text, &options).unwrap();
        assert!(
            !checked.issues().iter().any(|i| i.rule_id == RULE),
            "{text}: {:?}",
            checked.issues()
        );
    }
}
