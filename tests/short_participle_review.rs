//! ORTHOS_TEST_PRODUCTION_CACHE=... cargo test --test short_participle_review -- --include-ignored
use orthos::{
    CheckOptions, Checker, Corpus, MorphAnalyzer, Profile, RuleId, apply_editor_issue_replacements,
    apply_verified_issue_replacements, morph::IndexedMorphAnalyzer,
};

const RULE: &str = "ru.orthography.short_participle_single_n";

fn production(supplement: bool) -> Checker {
    let path = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full cache path");
    let model = IndexedMorphAnalyzer::open(path, supplement, 1).unwrap();
    assert!(model.has_large_opencorpora());
    Checker::with_morph_analyzer(Corpus::load_embedded().unwrap(), model)
}

#[test]
#[ignore = "requires full indexed OpenCorpora"]
fn supplemental_passive_witness_only_restores_an_editor_suggestion() {
    let checker = production(true);
    for profile in [Profile::Chat, Profile::Strict] {
        let mut options = CheckOptions::default();
        options.rule_filter.profile = profile;
        for (text, observed, expected) in [
            ("Задание выполненно вовремя.", "выполненно", "выполнено"),
            ("Работа выполненна.", "выполненна", "выполнена"),
            ("Документы отправленны утром.", "отправленны", "отправлены"),
            ("Проект завершенн вовремя.", "завершенн", "завершен"),
            ("Проект завершённ вовремя.", "завершённ", "завершён"),
        ] {
            let checked = checker.check_with_options(text, &options).unwrap();
            let [issue] = checked.issues() else {
                panic!("{text}: {:?}", checked.issues());
            };
            assert_eq!(issue.rule_id, RULE);
            assert_eq!(&text[issue.span.start..issue.span.end], observed);
            assert_eq!(issue.replacement.as_deref(), Some(expected));
            let proof = issue.proof.as_ref().unwrap();
            assert!(proof.is_review_only() && !proof.is_actionable());
            assert!(
                proof
                    .facts()
                    .iter()
                    .any(|f| f.key == "opencorpora_lemma_id")
            );
            let automatic = apply_verified_issue_replacements(text, checked.checked_issues());
            assert_eq!(automatic.text(), text);
            let manual = apply_editor_issue_replacements(text, checked.checked_issues());
            assert_eq!(manual.text(), text.replace(observed, expected));
            assert!(
                checker
                    .check_with_options(manual.text(), &options)
                    .unwrap()
                    .issues()
                    .is_empty()
            );
        }
    }

    // An explicit passive without the voice-less supplement already worked.
    let raw = production(false);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Chat;
    let text = "Задание выполненно вовремя.";
    let checked = raw.check_with_options(text, &options).unwrap();
    let [issue] = checked.issues() else {
        panic!("{:?}", checked.issues())
    };
    assert_eq!(issue.rule_id, RULE);
    assert_eq!(issue.replacement.as_deref(), Some("выполнено"));
}

#[test]
#[ignore = "requires full indexed OpenCorpora"]
fn requires_a_closed_word_and_an_uncontested_agreeing_subject() {
    let checker = production(true);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Chat;
    options
        .rule_filter
        .include_rule_ids
        .insert(RuleId::new(RULE).unwrap());
    for text in [
        "Задание выполнено вовремя.",
        "Задание рассчитанно.", // indexed adverb, not an unknown word
        "Задание собранно.",    // mixed adjective / participle
        "Девушка воспитанна.",
        "Задание выполненно",
        "Проект выполненн",
        "Проект выполненн...",
        "Задание выполненнно.",
        "Задание выполненное.",
        "Задание выполнЕнно.",
        "Выполненно вовремя.",
        "выполненно.",
        "Работа выполненно вовремя.",
        "Документы выполненно.",
        "Заданищефф выполненно.",
        "Я вижу задание выполненно.",
        "На задание выполненно.",
        "Задание\nвыполненно.",
        "Задание: выполненно.",
        "Задание @выполненно.",
        "Задание выполненно.txt",
        "Задание выполненно-проверено.",
        "Слово «задание выполненно».",
        "`Задание выполненно вовремя.`",
    ] {
        let checked = checker.check_with_options(text, &options).unwrap();
        assert!(
            checked.issues().is_empty(),
            "{text}: {:?}",
            checked.issues()
        );
    }
}
