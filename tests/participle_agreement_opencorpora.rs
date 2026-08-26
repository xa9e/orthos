use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, PartOfSpeech, Profile};
use std::collections::BTreeSet;
use std::path::PathBuf;

const RULE_ID: &str = "ru.grammar.participle_agreement_expanded";

fn opencorpora_for(forms: &[&str]) -> MorphLexicon {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let forms = forms
        .iter()
        .map(|value| (*value).to_owned())
        .collect::<BTreeSet<_>>();
    MorphLexicon::load_cache_for_forms(root.join("data/lexicon/opencorpora.bincache"), &forms)
        .expect("OpenCorpora cache loads")
}

fn checker_for(forms: &[&str]) -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    Checker::with_morph_lexicon(corpus, opencorpora_for(forms))
}

fn strict_options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

#[test]
fn opencorpora_expanded_participle_detects_gender_number_and_case_conflicts() {
    let checker = checker_for(&[
        "созданная",
        "созданный",
        "созданные",
        "созданному",
        "системой",
        "системе",
        "файл",
        "файлы",
        "файлу",
        "в",
    ]);
    for (text, expected_replacement) in [
        ("Созданная системой файл.", Some("Созданный системой файл")),
        ("Созданный системой файлы.", None),
        (
            "Созданный системой файлу.",
            Some("Созданному системой файлу"),
        ),
    ] {
        let issues = checker
            .check_with_options(text, &strict_options())
            .expect("checker succeeds")
            .into_issues();
        let issue = issues
            .iter()
            .find(|issue| issue.rule_id == RULE_ID)
            .unwrap_or_else(|| panic!("expanded participle issue expected for {text}: {issues:?}"));
        assert_eq!(issue.replacement.as_deref(), expected_replacement);
    }
}

#[test]
fn opencorpora_expanded_participle_keeps_agreeing_technical_chain_clean() {
    let checker = checker_for(&["созданный", "системой", "файл", "проекта", "сохранён"]);
    let issues = checker
        .check_with_options(
            "Созданный системой файл проекта сохранён.",
            &strict_options(),
        )
        .expect("checker succeeds")
        .into_issues();
    assert!(
        issues.iter().all(|issue| issue.rule_id != RULE_ID),
        "agreeing expanded participle must remain clean: {issues:?}"
    );
}

#[test]
fn opencorpora_adjective_participle_homonym_is_not_forced_into_participle_attachment() {
    let morph = opencorpora_for(&["данная", "системе", "параметр"]);
    let analyses = morph.analyze("данная");
    assert!(
        analyses
            .iter()
            .any(|analysis| analysis.pos == PartOfSpeech::Adjective)
            && analyses
                .iter()
                .any(|analysis| analysis.pos == PartOfSpeech::Participle),
        "test form must be adjective/participle-homonymous: {analyses:?}"
    );
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let checker = Checker::with_morph_lexicon(
        Corpus::load_dir(root.join("rules")).expect("corpus loads"),
        morph,
    );
    let issues = checker
        .check_with_options("Данная системе параметр.", &strict_options())
        .expect("checker succeeds")
        .into_issues();
    assert!(
        issues.iter().all(|issue| issue.rule_id != RULE_ID),
        "homonymous adjective/participle must make expanded rule abstain: {issues:?}"
    );
}

#[test]
fn opencorpora_short_participle_and_unknown_head_are_out_of_scope() {
    let checker = checker_for(&["создан", "созданная", "системой", "файл"]);
    for text in ["Файл создан системой.", "Созданная системой qzxfile."]
    {
        let issues = checker
            .check_with_options(text, &strict_options())
            .expect("checker succeeds")
            .into_issues();
        assert!(
            issues.iter().all(|issue| issue.rule_id != RULE_ID),
            "short/unknown-head case must remain clean for expanded rule: {text}: {issues:?}"
        );
    }
}
