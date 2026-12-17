use orthos::{
    AdjectiveForm, Animacy, Case, CheckOptions, Checker, Corpus, Gender, MorphLexicon, Number,
    PartOfSpeech, Profile,
};
use serde_json::Value;
use std::{collections::BTreeSet, path::PathBuf};

const RULE: &str = "ru.grammar.preposition_nominal_group_government_basic";
const DEMO: &str = include_str!("../data/lexicon/demo_morph.tsv");
const INVENTORY: &str = include_str!("../testdata/fixtures/morph/demo_adjective_paradigms.tsv");

fn corpus() -> Corpus {
    Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap()
}

fn options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

#[test]
fn demo_import_preserves_valid_homonyms_and_removes_generated_garbage() {
    let demo = MorphLexicon::demo();
    for word in [
        "красивыйому",
        "красиваой",
        "маленькийым",
        "весьым",
        "твойому",
        "нашым",
    ] {
        assert!(
            demo.analyze(word).is_empty(),
            "{word}: {:?}",
            demo.analyze(word)
        );
    }
    for (word, lemma, gender, case) in [
        ("красивому", "красивый", Gender::Masculine, Case::Dative),
        (
            "маленьким",
            "маленький",
            Gender::Masculine,
            Case::Instrumental,
        ),
        ("нашей", "наш", Gender::Feminine, Case::Genitive),
        ("всём", "весь", Gender::Masculine, Case::Prepositional),
        ("синем", "синий", Gender::Neuter, Case::Prepositional),
    ] {
        assert!(
            demo.analyze(word).iter().any(|a| a.lemma == lemma
                && a.pos == PartOfSpeech::Adjective
                && a.features.adjective_form == Some(AdjectiveForm::Full)
                && a.features.gender == Some(gender)
                && a.features.case == Some(case)),
            "{word}"
        );
    }
    for (word, animacy) in [
        ("красивый", Animacy::Inanimate),
        ("красивого", Animacy::Animate),
    ] {
        assert!(
            demo.analyze(word).iter().any(|a| a.lemma == "красивый"
                && a.features.gender == Some(Gender::Masculine)
                && a.features.number == Some(Number::Singular)
                && a.features.case == Some(Case::Accusative)
                && a.features.animacy == Some(animacy)),
            "{word}"
        );
    }
}

#[test]
fn adjective_government_repairs_with_reviewed_paradigms() {
    let checker = Checker::new(corpus());
    for line in include_str!("../testdata/fixtures/eval/practical_morph_paradigms.jsonl").lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        let input = row["input"].as_str().unwrap();
        let correction = row["correction"].as_str().unwrap();
        let issues = checker
            .check_with_options(input, &options())
            .unwrap()
            .into_issues();
        let relevant = issues
            .iter()
            .filter(|i| i.rule_id == RULE)
            .collect::<Vec<_>>();
        if input == correction {
            assert!(relevant.is_empty(), "{input}: {issues:?}");
        } else {
            assert_eq!(relevant.len(), 1, "{input}: {issues:?}");
            let issue = relevant[0];
            assert_eq!(
                format!(
                    "{}{}{}",
                    &input[..issue.span.start],
                    issue.replacement.as_deref().unwrap(),
                    &input[issue.span.end..]
                ),
                correction,
                "{input}"
            );
        }
    }
}

#[test]
fn preposition_and_cardinal_have_distinct_government_targets() {
    let morph = MorphLexicon::parse_tsv(concat!(
        "через\tчерез\tPREP\tindecl\n",
        "к\tк\tPREP\tindecl\n",
        "пять\tпять\tNUMR\tcase=nom|num_class=many\n",
        "пять\tпять\tNUMR\tcase=acc|num_class=many\n",
        "пяти\tпять\tNUMR\tcase=gen|num_class=many\n",
        "пяти\tпять\tNUMR\tcase=dat|num_class=many\n",
        "пяти\tпять\tNUMR\tcase=prep|num_class=many\n",
        "минут\tминута\tNOUN\tgender=fem|number=plur|case=gen|animacy=inan\n",
        "минутам\tминута\tNOUN\tgender=fem|number=plur|case=dat|animacy=inan\n",
        "минуту\tминута\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n",
        "новых\tновый\tADJ\tnumber=plur|case=gen|adj_form=full\n",
    ));
    let checker = Checker::with_morph_lexicon(corpus(), morph);
    for text in [
        "через пять минут",
        "через пять новых минут",
        "к пяти минутам",
    ] {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        assert!(
            !issues.iter().any(
                |i| i.rule_id.as_str().starts_with("ru.grammar.preposition_")
                    || i.rule_id.as_str().starts_with("ru.grammar.numeral_")
            ),
            "{text}: {issues:?}"
        );
    }
    for (text, prefix) in [
        ("к пять минут", "ru.grammar.preposition_"),
        ("через пять минуту", "ru.grammar.numeral_"),
    ] {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        assert!(
            issues
                .iter()
                .any(|i| i.rule_id.as_str().starts_with(prefix)),
            "{text}: {issues:?}"
        );
    }
}

#[test]
#[ignore = "requires verified production morphology; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn reviewed_adjective_readings_crosscheck_production_cache() {
    let path = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("explicit cache path");
    let lemmas = INVENTORY
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split('\t').next())
        .collect::<BTreeSet<_>>();
    let forms = DEMO
        .lines()
        .filter_map(|line| {
            let mut columns = line.split('\t');
            let form = columns.next()?;
            let lemma = columns.next()?;
            let pos = columns.next()?;
            let features = columns.next()?;
            (lemmas.contains(lemma) && pos == "ADJ" && features.contains("adj_form=full"))
                .then(|| form.to_owned())
        })
        .collect::<BTreeSet<_>>();
    let demo = MorphLexicon::parse_tsv(DEMO);
    let production =
        MorphLexicon::load_cache_for_forms(path, &forms).expect("verified cache loads");
    let normalize = |s: &str| s.replace('ё', "е");
    let mut checked = 0;
    let mut missing = Vec::new();
    let mut documented_variants = Vec::new();
    for form in &forms {
        for reading in demo.analyze(form).iter().filter(|a| {
            a.form == *form
                && lemmas.contains(a.lemma.as_str())
                && a.pos == PartOfSpeech::Adjective
                && a.features.adjective_form == Some(AdjectiveForm::Full)
        }) {
            checked += 1;
            let supported = production.analyze(form).iter().any(|external| {
                normalize(&external.lemma) == normalize(&reading.lemma)
                    && normalize(&external.form) == normalize(&reading.form)
                    && external.pos == reading.pos
                    && external.features.case == reading.features.case
                    && external.features.number == reading.features.number
                    && external.features.gender == reading.features.gender
                    && reading.features.animacy.is_none_or(|animacy| {
                        external
                            .features
                            .animacy
                            .is_none_or(|observed| observed == animacy)
                    })
            });
            if !supported {
                // The pinned OpenCorpora release omits these literary feminine
                // instrumentals. Keep the exception exact, not suffix-based.
                // See docs/MORPHOLOGY_CACHE.md for independent grammar sources.
                let documented = matches!(
                    (reading.form.as_str(), reading.lemma.as_str()),
                    ("нашею", "наш") | ("вашею", "ваш") | ("всею", "весь") | ("второю", "второй")
                ) && reading.features.case == Some(Case::Instrumental)
                    && reading.features.number == Some(Number::Singular)
                    && reading.features.gender == Some(Gender::Feminine)
                    && reading.features.animacy.is_none();
                if documented {
                    documented_variants.push(reading.form.clone());
                } else {
                    missing.push(format!(
                        "{} {} {:?}",
                        reading.form, reading.lemma, reading.features.raw_tags
                    ));
                }
            }
        }
    }
    println!(
        "production crosscheck: {checked} readings, {} cache-supported, {} documented variants {:?}, {} unexpected omissions",
        checked - missing.len() - documented_variants.len(),
        documented_variants.len(),
        documented_variants,
        missing.len()
    );
    assert_eq!(checked, 1323);
    assert!(
        missing.is_empty(),
        "unmatched readings:\n{}",
        missing.join("\n")
    );
}

#[test]
fn synthesized_accusative_keeps_animacy_and_does_not_duplicate_explicit_readings() {
    let morph = MorphLexicon::parse_tsv(concat!(
        "синий\tсиний\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "синий\tсиний\tADJ\tgender=masc|number=sing|case=acc|adj_form=full|animacy=inan\n",
        "синего\tсиний\tADJ\tgender=masc|number=sing|case=gen|adj_form=full\n",
        "синие\tсиний\tADJ\tnumber=plur|case=nom|adj_form=full\n",
        "синих\tсиний\tADJ\tnumber=plur|case=gen|adj_form=full\n",
        "синее\tсиний\tADJ\tgender=neut|number=sing|case=nom|adj_form=full\n",
    ));
    for (form, expected) in [
        ("синий", Some(Animacy::Inanimate)),
        ("синего", Some(Animacy::Animate)),
        ("синие", Some(Animacy::Inanimate)),
        ("синих", Some(Animacy::Animate)),
        ("синее", None),
    ] {
        let readings = morph
            .analyze(form)
            .into_iter()
            .filter(|a| a.features.case == Some(Case::Accusative))
            .collect::<Vec<_>>();
        assert_eq!(readings.len(), 1, "{form}: {readings:?}");
        assert_eq!(readings[0].features.animacy, expected, "{form}");
        assert_eq!(
            orthos::MorphFeatures::parse(
                &readings[0]
                    .features
                    .raw_tags
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("|")
            )
            .animacy,
            expected,
            "{form}"
        );
    }
}
