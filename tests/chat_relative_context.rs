//! Contrast checks on full OpenCorpora, independent of the benchmark examples.
//! ORTHOS_TEST_PRODUCTION_CACHE=... cargo test --test chat_relative_context -- --ignored
use orthos::{
    CheckOptions, Checker, Corpus, MorphAnalyzer, Profile, RuleId, morph::IndexedMorphAnalyzer,
};

const RULE: &str = "ru.grammar.relative_pronoun_case_role_basic";

#[test]
#[ignore = "requires indexed OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn a_nearby_noun_or_finite_verb_is_not_always_the_controller() {
    let path = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full cache path");
    for supplement in [false, true] {
        let morph = IndexedMorphAnalyzer::open(&path, supplement, 1).unwrap();
        assert!(morph.has_large_opencorpora());
        let checker = Checker::with_morph_analyzer(Corpus::load_embedded().unwrap(), morph);
        let mut options = CheckOptions::default();
        options.rule_filter.profile = Profile::Chat;
        for explicit in [false, true] {
            if explicit {
                options
                    .rule_filter
                    .include_rule_ids
                    .insert(RuleId::new(RULE).unwrap());
            }
            let check = |text: &str, expected: Option<&str>| {
                let checked = checker.check_with_options(text, &options).unwrap();
                let mut hits = checked
                    .issues()
                    .iter()
                    .filter(|issue| issue.rule_id == RULE);
                match (hits.next(), expected) {
                    (None, None) => {}
                    (Some(issue), Some(replacement)) => {
                        assert_eq!(issue.replacement.as_deref(), Some(replacement), "{text}");
                        assert!(issue.proof.as_ref().unwrap().is_review_only());
                        assert!(hits.next().is_none(), "{text}");
                    }
                    (hit, _) => panic!("{text}: expected {expected:?}, got {hit:?}"),
                }
            };
            // Positive neighbours prevent a blanket veto on помочь or animate nouns.
            check("Это спортсмен, которого я помогаю.", Some("которому"));
            check("Мы видели девочку, который он встретил.", Some("которую"));

            // The position of the infinitive must not change object ownership.
            for gap in [
                "",
                "друзьям ",
                "в прошлом году ",
                "в прошлом учебном году ",
                "им в прошлом учебном году ",
            ] {
                check(&format!("Это статья, которую я помог {gap}написать."), None);
            }
            for text in [
                "Это обед, который я помог, пока ты спал, приготовить.",
                "Это игра, которую я помог, как и обещал, провести.",
                // The head and its dependent can license different attachments.
                "Система описывает параметры, для которой новая версия работает.",
                "Редактор описывает параметры, для которого новая версия работает.",
                "Мы нашли фотографию сына, которую я потерял.",
                "Мы нашли фотографию сына, которого я потерял.",
                "Я встретил одного из друзей, которому я помог.",
                "Я встретил одного из друзей, которым я помог.",
                "Каждый из друзей, которому я помог, позвонил.",
                "Это та из сестёр, которую я видел.",
                "Это мы с сыном, которых ты видел.",
                "Это мы с сыном, которого ты видел.",
                "Вы с братом, которым я помог, уже дома.",
                "Вы с братом, которому я помог, уже дома.",
                // Avoid imposing grammatical gender on a possible reference to a woman.
                "Это логопед, которая обучает девочку.",
                "Это врач, которую я видел.",
                "Это врач, которой я помог.",
                "Это врач, с которой я работаю.",
                "Это врач, кабинет которой находится в поликлинике.",
            ] {
                check(text, None);
            }
        }
    }
}
