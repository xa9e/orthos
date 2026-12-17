use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
use std::path::PathBuf;

const COMPOUND: &str = "ru.grammar.compound_numeral_nominal_group_agreement_basic";
const TYPED: &str = "ru.grammar.typed_compound_numeral_nominal_group_agreement_basic";
const SINGLE: &str = "ru.grammar.numeral_nominal_group_agreement_basic";

fn checker(external_style: bool) -> Checker {
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let source = include_str!("../data/lexicon/demo_morph.tsv");
    let mut rows = String::new();
    for line in source.lines() {
        // Match the OpenCorpora POS and Anum/Apro discrepancy; keep the full
        // inflection inventory identical across both test backends.
        if external_style && line.contains("\tодин\tNUMR\t") {
            rows.push_str(
                &line
                    .replace("\tодин\tNUMR\t", "\tодин\tADJ\t")
                    .replace("num_class=one|", "adj_form=full|Anum|Apro|"),
            );
        } else {
            rows.push_str(line);
        }
        rows.push('\n');
    }
    if external_style {
        // The production cache also has an abbreviation СТО in the
        // lowercase "сто" lookup bucket. Preserve both lexical readings.
        rows.push_str("сто\tсто\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan|Abbr|Fixd\n");
        rows.push_str("сто\tсто\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan|Abbr|Fixd\n");
    }
    Checker::with_morph_lexicon(
        corpus,
        MorphLexicon::parse_tsv(&rows).with_curated_project_supplement(),
    )
}

#[test]
fn compound_cardinal_role_is_independent_of_dictionary_pos() {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    for external in [false, true] {
        let checker = checker(external);
        for line in
            include_str!("../testdata/fixtures/eval/practical_compound_cardinal_roles.jsonl")
                .lines()
        {
            let row: serde_json::Value = serde_json::from_str(line).unwrap();
            let input = row["input"].as_str().unwrap();
            let expected = row["correction"].as_str().unwrap();
            let issues = checker
                .check_with_options(input, &options)
                .unwrap()
                .into_issues();
            if input != expected {
                let required = row["expectations"]["input_must_trigger"][0]
                    .as_str()
                    .unwrap();
                let issue = issues
                    .iter()
                    .find(|i| i.rule_id == required)
                    .unwrap_or_else(|| panic!("external={external}, {input}: {issues:?}"));
                assert_eq!(
                    format!(
                        "{}{}{}",
                        &input[..issue.span.start],
                        issue.replacement.as_deref().expect("exact compound repair"),
                        &input[issue.span.end..]
                    ),
                    expected,
                    "external={external}, {input}"
                );
                assert!(
                    !issues.iter().any(|i| i.rule_id == SINGLE),
                    "{input}: {issues:?}"
                );
            } else {
                assert!(
                    !issues.iter().any(|i| i.rule_id == COMPOUND
                        || i.rule_id == TYPED
                        || i.rule_id == SINGLE),
                    "external={external}, {input}: {issues:?}"
                );
            }
        }
    }
}

#[test]
fn postposed_temporal_preposition_does_not_claim_following_subject() {
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let morph = MorphLexicon::parse_tsv(concat!(
        "спустя\tспустя\tPREP\tindecl\n",
        "несколько\tнесколько\tNUMR\tcase=nom\n",
        "минут\tминута\tNOUN\tgender=fem|number=plur|case=gen|animacy=inan\n",
        "минуту\tминута\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n",
        "минутой\tминута\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n",
        "реплика\tреплика\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        "реплику\tреплика\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n",
        "резервная\tрезервный\tADJ\tgender=fem|number=sing|case=nom|adj_form=full\n",
        "резервную\tрезервный\tADJ\tgender=fem|number=sing|case=acc|adj_form=full\n",
        "отключилась\tотключиться\tVERB\tgender=fem|number=sing|tense=past|verb_form=finite\n",
    ));
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    for text in [
        "Несколько минут спустя резервная реплика отключилась.",
        "Минуту спустя резервная реплика отключилась.",
        "Спустя минуту резервная реплика отключилась.",
    ] {
        let issues = checker
            .check_with_options(text, &options)
            .unwrap()
            .into_issues();
        assert!(
            !issues
                .iter()
                .any(|i| i.rule_id.as_str().starts_with("ru.grammar.preposition_")),
            "{text}: {issues:?}"
        );
    }
    let issues = checker
        .check_with_options("Спустя минутой резервная реплика отключилась.", &options)
        .unwrap()
        .into_issues();
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id.as_str().starts_with("ru.grammar.preposition_")),
        "{issues:?}"
    );
}

#[test]
fn modifier_repair_cannot_break_proven_preposition_case() {
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let morph = MorphLexicon::parse_tsv(concat!(
        "согласно\tсогласно\tPREP\tindecl\n",
        "первому\tпервое\tNOUN\tgender=neut|number=sing|case=dat|animacy=inan\n",
        "первому\tпервый\tADJ\tgender=masc|number=sing|case=dat|adj_form=full|Anum\n",
        "первого\tпервый\tADJ\tgender=masc|number=sing|case=gen|adj_form=full|Anum\n",
        "проекта\tпроект\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n",
        "проекту\tпроект\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n",
    ));
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    let issues = checker
        .check_with_options("Согласно первому проекта", &options)
        .unwrap()
        .into_issues();
    assert!(
        issues.iter().all(|i| i
            .replacement
            .as_deref()
            .is_none_or(|r| !r.contains("первого проекта"))),
        "{issues:?}"
    );
}

#[test]
fn demo_keeps_counted_duration_to_the_left_of_spustya() {
    let checker = checker(false);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    for text in [
        "Несколько минут спустя резервная реплика отключился.",
        "Несколько минут спустя резервная реплика отключилась.",
        "Пять минут спустя резервная реплика отключилась.",
        "Минуту спустя резервная реплика отключилась.",
        "Спустя минуту резервная реплика отключилась.",
    ] {
        let issues = checker
            .check_with_options(text, &options)
            .unwrap()
            .into_issues();
        assert!(
            !issues
                .iter()
                .any(|i| i.rule_id.as_str().starts_with("ru.grammar.preposition_")),
            "{text}: {issues:?}"
        );
    }
    let issues = checker
        .check_with_options("Спустя минутой резервная реплика отключилась.", &options)
        .unwrap()
        .into_issues();
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == "ru.grammar.preposition_government_basic"
                && i.replacement.as_deref() == Some("Спустя минуту")),
        "{issues:?}"
    );
}
