use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
use serde_json::Value;
use std::path::PathBuf;

fn corpus() -> Corpus {
    Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap()
}

fn options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

#[test]
fn verb_valency_fixture_preserves_context_and_exact_correction() {
    let checker = Checker::new(corpus());
    for line in include_str!("../testdata/fixtures/eval/practical_verb_valency.jsonl").lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        let text = row["input"].as_str().unwrap();
        let corrected = row["correction"].as_str().unwrap();
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        if text == corrected {
            assert!(
                !issues.iter().any(|i| i
                    .rule_id
                    .as_str()
                    .starts_with("ru.grammar.verb_government_")),
                "{text}: {issues:?}"
            );
            continue;
        }
        let rule = row["expectations"]["input_must_trigger"][0]
            .as_str()
            .unwrap();
        let issue = issues
            .iter()
            .find(|i| i.rule_id == rule)
            .unwrap_or_else(|| panic!("{text}: {issues:?}"));
        if rule == "ru.grammar.verb_government_expanded" {
            // The expanded seed intentionally retains its diagnostic-only policy.
            assert!(issue.replacement.is_none(), "{text}");
        } else {
            let replacement = issue
                .replacement
                .as_deref()
                .expect("modeled paradigm permits repair");
            assert_eq!(
                format!(
                    "{}{}{}",
                    &text[..issue.span.start],
                    replacement,
                    &text[issue.span.end..]
                ),
                corrected,
                "{text}"
            );
        }
        let issues = checker
            .check_with_options(corrected, &options())
            .unwrap()
            .into_issues();
        assert!(
            !issues.iter().any(|i| i.rule_id == rule),
            "{corrected}: {issues:?}"
        );
    }
}

#[test]
fn ambiguous_verb_lemmas_cannot_prove_a_case_conflict() {
    let lexicon = MorphLexicon::parse_tsv(
        "форма\tпроверять\tVERB\tverb_form=finite|number=sing|person=3\n\
         форма\tпомогать\tVERB\tverb_form=finite|number=sing|person=3\n\
         проекту\tпроект\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n\
         проект\tпроект\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n",
    );
    let checker = Checker::with_morph_lexicon(corpus(), lexicon);
    let issues = checker
        .check_with_options("Он форма проекту.", &options())
        .unwrap()
        .into_issues();
    assert!(
        !issues.iter().any(|i| i
            .rule_id
            .as_str()
            .starts_with("ru.grammar.verb_government_")),
        "{issues:?}"
    );
}

#[test]
fn secondary_cases_are_preserved_through_preposition_and_verb_government() {
    let morph = MorphLexicon::parse_tsv(concat!(
        "лежал\tлежать\tVERB\tVERB|masc|sing|past|intr\n",
        "на\tна\tPREP\tindecl\n",
        "краю\tкрай\tNOUN\tmasc|sing|loc2|inan\n",
        "краю\tкрай\tNOUN\tmasc|sing|datv|inan\n",
        "краю\tкрай\tNOUN\tmasc|sing|gen2|inan\n",
        "краем\tкрай\tNOUN\tmasc|sing|ablt|inan\n",
        "крае\tкрай\tNOUN\tmasc|sing|loct|inan\n",
        "в\tв\tPREP\tindecl\n",
        "лесу\tлес\tNOUN\tmasc|sing|loc2|inan\n",
        "лесом\tлес\tNOUN\tmasc|sing|ablt|inan\n",
    ));
    let checker = Checker::with_morph_lexicon(corpus(), morph);
    for (text, conflict) in [
        ("Лежал на краю.", false),
        ("Лежал на крае.", false),
        ("Лежал в лесу.", false),
        ("Лежал на краем.", true),
        ("Лежал в лесом.", true),
    ] {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        assert_eq!(
            issues
                .iter()
                .any(|i| i.rule_id == "ru.grammar.verb_government_basic"),
            conflict,
            "{text}: {issues:?}"
        );
        if !conflict {
            assert!(
                !issues
                    .iter()
                    .any(|i| i.rule_id.as_str().starts_with("ru.grammar.preposition_")),
                "{text}: {issues:?}"
            );
        }
    }
}

#[test]
fn temporal_adjunct_does_not_inherit_instrumental_valency() {
    let morph = MorphLexicon::parse_tsv(concat!(
        "работала\tработать\tVERB\tVERB|femn|sing|past|intr\n",
        "с\tс\tPREP\tindecl\n",
        "утра\tутро\tNOUN\tneut|sing|gent|inan\n",
        "утром\tутро\tNOUN\tneut|sing|ablt|inan\n",
        "раннего\tранний\tADJ\tneut|sing|gent|adj_form=full\n",
        "раннему\tранний\tADJ\tneut|sing|datv|adj_form=full\n",
        "утру\tутро\tNOUN\tneut|sing|datv|inan\n",
        "коллегу\tколлега\tNOUN\tfemn|sing|accs|anim\n",
        "коллегой\tколлега\tNOUN\tfemn|sing|ablt|anim\n",
        "коллеги\tколлега\tNOUN\tfemn|sing|gent|anim\n",
        "ранним\tранний\tADJ\tneut|sing|ablt|adj_form=full\n",
        "документам\tдокумент\tNOUN\tmasc|plur|datv|inan\n",
        "документами\tдокумент\tNOUN\tmasc|plur|ablt|inan\n",
        "новым\tновый\tADJ\tplur|datv|adj_form=full\n",
        "новыми\tновый\tADJ\tplur|ablt|adj_form=full\n",
        "понедельника\tпонедельник\tNOUN\tmasc|sing|gent|inan\n",
        "над\tнад\tPREP\tindecl\n",
        "задачу\tзадача\tNOUN\tfemn|sing|accs|inan\n",
    ));
    let checker = Checker::with_morph_lexicon(corpus(), morph);
    for (text, conflict) in [
        ("Работала с утра.", false),
        ("Работала с раннего утра.", false),
        ("Работала с коллегой.", false),
        ("Работала с коллегу.", true),
        ("Работала с коллеги.", true),
        ("Работала с утру.", true),
        ("Работала с раннему утра.", true),
    ] {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        assert_eq!(
            issues
                .iter()
                .any(|i| i.rule_id == "ru.grammar.verb_government_basic"),
            conflict,
            "{text}: {issues:?}"
        );
    }
    for (text, corrected) in [
        (
            "Работала с утра с документам.",
            "Работала с утра с документами.",
        ),
        (
            "Работала с раннего утра с новым документам.",
            "Работала с раннего утра с новыми документами.",
        ),
        (
            "Работала с раннего утра с коллегу.",
            "Работала с раннего утра с коллегой.",
        ),
        (
            "Работала с понедельника с утра с коллегу.",
            "Работала с понедельника с утра с коллегой.",
        ),
    ] {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        let issue = issues
            .iter()
            .find(|i| i.rule_id == "ru.grammar.verb_government_basic")
            .unwrap_or_else(|| panic!("{text}: {issues:?}"));
        assert_eq!(
            format!(
                "{}{}{}",
                &text[..issue.span.start],
                issue
                    .replacement
                    .as_deref()
                    .expect("exact scoped correction"),
                &text[issue.span.end..]
            ),
            corrected
        );
        assert!(
            !checker
                .check_with_options(corrected, &options())
                .unwrap()
                .into_issues()
                .iter()
                .any(|i| i.rule_id == "ru.grammar.verb_government_basic"),
            "{corrected}"
        );
    }
    for text in [
        "Работала с раннего утра с документами.",
        "Работала с утра, с коллегу.",
        "Работала с утра\nс коллегу.",
        "Работала\nс утра с коллегу.",
        "Работала с утра. С коллегу.",
        "Работала с утра с понедельника с утра с коллегу.",
    ] {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        assert!(
            !issues
                .iter()
                .any(|i| i.rule_id == "ru.grammar.verb_government_basic"
                    && i.span.end == text.trim_end_matches('.').len()),
            "{text}: {issues:?}"
        );
    }
}

#[test]
fn prepositional_quantity_requires_case_and_number_in_the_same_reading() {
    let morph = MorphLexicon::parse_tsv(concat!(
        "говорили\tговорить\tVERB\tVERB|plur|past|intr\n",
        "о\tо\tPREP\tindecl\n",
        "двух\tдва\tNUMR\tloct\n",
        "двух\tдва\tNUMR\tgent\n",
        "одном\tодин\tNUMR\tloct|sing|masc\n",
        "дому\tдом\tNOUN\tmasc|sing|loc2|inan\n",
        "дому\tдом\tNOUN\tmasc|plur|datv|inan\n",
        "домах\tдом\tNOUN\tmasc|plur|loct|inan\n",
        "доме\tдом\tNOUN\tmasc|sing|loct|inan\n",
        "берегу\tберег\tNOUN\tmasc|sing|loc2|inan\n",
        "берегах\tберег\tNOUN\tmasc|plur|loct|inan\n",
    ));
    let checker = Checker::with_morph_lexicon(corpus(), morph);
    const RULE: &str = "ru.grammar.verb_government_basic";
    for (text, corrected) in [
        ("Говорили о двух дому.", "Говорили о двух домах."),
        ("Говорили о двух берегу.", "Говорили о двух берегах."),
        ("Говорили о двух доме.", "Говорили о двух домах."),
        ("Говорили о одном домах.", "Говорили о одном доме."),
    ] {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        let issue = issues
            .iter()
            .find(|i| i.rule_id == RULE)
            .unwrap_or_else(|| panic!("{text}: {issues:?}"));
        assert_eq!(
            format!(
                "{}{}{}",
                &text[..issue.span.start],
                issue.replacement.as_deref().expect("exact correction"),
                &text[issue.span.end..]
            ),
            corrected
        );
    }
    for text in [
        "Говорили о двух домах.",
        "Говорили о доме.",
        "Говорили о одном доме.",
    ] {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        assert!(
            !issues.iter().any(|i| i.rule_id == RULE),
            "{text}: {issues:?}"
        );
    }
}
