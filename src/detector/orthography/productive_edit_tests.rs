mod productive_edit_tests {
    use super::*;
    use crate::morph::{IndexedMorphAnalyzer, MorphAnalysis, MorphLexicon};

    fn find(model: &dyn MorphAnalyzer, word: &str) -> Option<(String, SpellingEditKind)> {
        let analysis = AnalysisContext::new(word, model);
        let ctx = DetectorContext::new(&analysis);
        match productive_edit_choice(&ctx, word) {
            Ok(Some(EditChoice::Single(c))) => Some((c.surface, c.kind)),
            _ => None,
        }
    }

    #[test]
    fn productive_edits_are_not_licensed_by_the_demo() {
        let model = MorphLexicon::demo();
        for word in [
            "заседагие",
            "олгоритм",
            "докумнеты",
            "обстрактно",
            "программист",
            "чисто",
        ] {
            assert_eq!(find(&model, word), None);
        }
    }

    #[test]
    fn productive_edit_budget_never_returns_a_partial_winner() {
        #[derive(Debug)]
        struct One;
        impl MorphAnalyzer for One {
            fn analyze(&self, s: &str) -> Vec<MorphAnalysis> {
                panic!("unexpected over-budget lookup: {s}");
            }
        }
        let mut search = EditSearch {
            morph: &One,
            source: "олгоритм",
            scratch: String::new(),
            left: 0,
            alternative: None,
            found: Some((
                0,
                SpellingCandidate {
                    surface: "алгоритм".to_owned(),
                    kind: SpellingEditKind::Substitution,
                },
            )),
        };
        assert!(search.probe(0, 1, &['е'], None).is_err());
    }

    #[test]
    fn symmetric_miss_preserves_two_manual_options_without_favoring_search_order() {
        let Some(path) = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE") else {
            return;
        };
        for (supplement, limit) in [(false, 0), (true, 1), (false, 64)] {
            let model = IndexedMorphAnalyzer::open(&path, supplement, limit).unwrap();
            let surface = "наьираемого";
            let analysis = AnalysisContext::new(surface, &model);
            let ctx = DetectorContext::new(&analysis);
            let Ok(Some(EditChoice::Ambiguous(pair))) = productive_edit_choice(&ctx, surface)
            else {
                panic!("the key ь is equally close to т and б");
            };
            assert_eq!(pair, ["набираемого", "натираемого"]);
            // A plausible dropped letter, suffix or known surface still
            // blocks *both* a singleton and a list of choices.
            for keep in [
                "предагать",
                "читаеп",
                "набираемого",
                "натираемого",
                "дрожашему",
                "наьираемого2",
            ] {
                let analysis = AnalysisContext::new(keep, &model);
                let ctx = DetectorContext::new(&analysis);
                assert!(
                    productive_edit_choice(&ctx, keep).ok().flatten().is_none(),
                    "{keep}"
                );
            }
            model.check_health().unwrap();
        }
    }

    #[test]
    fn productive_edits_on_full_release_if_requested() {
        let Some(path) = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE") else {
            return;
        };
        use SpellingEditKind::{ExtraLetter, MissingLetter, Substitution, Transposition};
        // Test the generator directly, with no exact map, rule, or curated
        // supplement. Multiple readings of one word are not competing repairs.
        for limit in [0, 1, 64] {
            let model = IndexedMorphAnalyzer::open(&path, false, limit).unwrap();
            assert!(model.has_large_opencorpora());
            for (bad, good, kind) in [
                ("заседагие", "заседание", SpellingEditKind::KeyboardNeighbor),
                (
                    "клавратура",
                    "клавиатура",
                    SpellingEditKind::KeyboardNeighbor,
                ),
                ("програима", "программа", SpellingEditKind::KeyboardNeighbor),
                (
                    "пожклуйста",
                    "пожалуйста",
                    SpellingEditKind::KeyboardNeighbor,
                ),
                ("обстрактно", "абстрактно", Substitution),
                ("олгоритм", "алгоритм", Substitution),
                ("розработчики", "разработчики", Substitution),
                ("розвёрнутый", "развёрнутый", Substitution),
                ("розвернутый", "развернутый", Substitution),
                ("серёзность", "серьёзность", MissingLetter),
                ("серезность", "серьезность", MissingLetter),
                ("докумнеты", "документы", Transposition),
                ("предпринимателство", "предпринимательство", MissingLetter),
                ("обстоятелство", "обстоятельство", MissingLetter),
                ("отсрочька", "отсрочка", ExtraLetter),
            ] {
                assert_eq!(find(&model, bad), Some((good.to_owned(), kind)), "{bad}");
                assert_eq!(find(&model, good), None, "{good}");
            }
            for word in [
                "наьираемого", // набираемого / натираемого
                "совещанте",   // совещание / совещанье
                "предагать",   // прелагать / предлагать
                "приветик",
                "читаеп",
                "знаеу",
                "созвона",
                "пересборки",
                "трассиров",
                "подрожатель",
                "промжете",
                "дрожашему",
                "сиводня",
                "спутнки",
                "разработчки",
                "увидили",
                "празник",
                "чуствовать",
                "чисто",
                "неполучается",
                "компания",
                "телеграм",
                "алгорит",
                "докумен",
                "олГоритм",
                "докумнеты2",
                "докум_неты",
                "oлгоритм",
            ] {
                assert_eq!(find(&model, word), None, "{word}");
            }
            model.check_health().unwrap();
        }
    }
}
