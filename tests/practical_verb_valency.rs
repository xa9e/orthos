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
