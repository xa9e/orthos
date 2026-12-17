//! Run the full-index checks with ORTHOS_TEST_PRODUCTION_CACHE set and
//! cargo test --test chat_agreement_roles -- --include-ignored
use orthos::{
    CheckOptions, Checker, Corpus, MorphAnalyzer, Profile, apply_verified_issue_replacements,
    morph::IndexedMorphAnalyzer,
};

fn chat() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Chat;
    options
}

#[test]
fn a_nominative_personal_subject_can_own_a_verb_across_eto() {
    let checker = Checker::new(Corpus::load_embedded().unwrap());
    for text in [
        "вы это видели",
        "Вы уже это видели?",
        "они это сделали",
        "мы это сделали",
    ] {
        let checked = checker.check_with_options(text, &chat()).unwrap();
        assert!(
            checked.issues().is_empty(),
            "{text}: {:?}",
            checked.issues()
        );
    }
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn chat_ambiguity_does_not_trigger_a_fix_or_a_spurious_recheck() {
    let path = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full cache path");
    for supplement in [false, true] {
        let morph = IndexedMorphAnalyzer::open(&path, supplement, 1).unwrap();
        assert!(morph.has_large_opencorpora());
        let checker = Checker::with_morph_analyzer(Corpus::load_embedded().unwrap(), morph);
        for text in [
            "вряд ли буду на встрече",
            "я вряд ли успею на поезд",
            "навряд ли будем дома",
            "Едва ли придёшь",
            "ВРЯД ЛИ БУДУ",
            "вы это видели",
            "Вы это уже видели?",
            "Мы это уже обсуждали",
            "Они это уже знали",
            "Ли пришёл",
            "ты куда пропал?",
            "ты куда пропала?",
            "Вы куда пропали?",
            "мы куда идём?",
        ] {
            let checked = checker.check_with_options(text, &chat()).unwrap();
            assert!(
                checked.issues().is_empty(),
                "{text}: {:?}",
                checked.issues()
            );
            assert_eq!(
                apply_verified_issue_replacements(text, checked.checked_issues()).text(),
                text
            );
        }

        // Neither the proper name nor a real mismatched personal subject is
        // hidden. A separate genuine correction in the sentence survives.
        for (text, expected) in [
            ("Ли буду на встрече", "Ли будет на встрече"),
            ("Вы это видела?", "Вы это видели?"),
            ("Вряд ли буду, я незнаю", "Вряд ли буду, я не знаю"),
        ] {
            let checked = checker.check_with_options(text, &chat()).unwrap();
            let fixed = apply_verified_issue_replacements(text, checked.checked_issues());
            assert_eq!(fixed.text(), expected, "{text}: {:?}", checked.issues());
        }
    }
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn plausible_other_roles_veto_only_the_spurious_subject_agreement() {
    let path = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full cache path");
    let rule = "ru.grammar.subject_predicate_agreement_basic";
    for supplement in [false, true] {
        let morph = IndexedMorphAnalyzer::open(&path, supplement, 1).unwrap();
        assert!(morph.has_large_opencorpora());
        let checker = Checker::with_morph_analyzer(Corpus::load_embedded().unwrap(), morph);
        for profile in [Profile::Chat, Profile::Strict] {
            let mut options = chat();
            options.rule_filter.profile = profile;
            for text in [
                "Справа от сцены стоял прожектор.",
                "Разрешение, которое к началу зимы уже утратило силу.",
                "На совещание пришла юрист Орлова.",
                "Наши чемоданы привезла машина из гостиницы.",
                "Звонок в дверь услышала только младшая дочь.",
                "Ты правда приехал?",
                "Мы правда приехали.",
                "Ты правда не приехал?",
                "Слева от дома лежал коврик.",
                "Сумку забрал курьер.",
                "Сроки сдвинула новая команда.",
            ] {
                let checked = checker.check_with_options(text, &options).unwrap();
                assert!(
                    checked.issues().iter().all(|i| i.rule_id != rule),
                    "{text}: {:?}",
                    checked.issues()
                );
            }
            for (text, expected) in [
                (
                    "Пассажиры приехал к началу зимы.",
                    "Пассажиры приехали к началу зимы.",
                ),
                ("Друзья позвал его.", "Друзья позвали его."),
                ("Мы правда приехал.", "Мы правда приехали."),
            ] {
                let checked = checker.check_with_options(text, &options).unwrap();
                let fixed = apply_verified_issue_replacements(text, checked.checked_issues());
                assert_eq!(fixed.text(), expected, "{text}: {:?}", checked.issues());
            }
        }
    }
}
