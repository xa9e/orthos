mod productive_edit_tests {
    use super::*;
    use crate::morph::{IndexedMorphAnalyzer, MorphAnalysis, MorphLexicon};

    fn find(model: &dyn MorphAnalyzer, word: &str) -> Option<(String, SpellingEditKind)> {
        let analysis = AnalysisContext::new(word, model);
        let ctx = DetectorContext::new(&analysis);
        match productive_edit_choice(&ctx, word, true) {
            Ok(Some(EditChoice::Single(c))) => Some((c.surface, c.kind)),
            _ => None,
        }
    }

    #[test]
    fn productive_edits_are_not_licensed_by_the_demo() {
        let model = MorphLexicon::demo();
        for word in [
            "миунт",
            "докмент",
            "докуимент",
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
            let Ok(Some(EditChoice::Ambiguous(pair))) = productive_edit_choice(&ctx, surface, true)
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
                    productive_edit_choice(&ctx, keep, true)
                        .ok()
                        .flatten()
                        .is_none(),
                    "{keep}"
                );
            }
            model.check_health().unwrap();
        }
    }

    fn verb_pair(
        model: &dyn MorphAnalyzer,
        source: &str,
    ) -> std::result::Result<Option<[String; 2]>, ()> {
        let analysis = AnalysisContext::new(source, model);
        let ctx = DetectorContext::new(&analysis);
        // No ordinary edit, not even an ambiguous one, on a short surface.
        assert!(matches!(
            productive_edit_choice(&ctx, source, true),
            Ok(None)
        ));
        contextual_keyboard_pair(&ctx, source)
    }

    #[test]
    fn contextual_keyboard_pairs_require_production() {
        let partial = MorphLexicon::parse_tsv(
            "пишет\tписать\tVERB\tVERB,indc,3per,sing,pres\t1\t1\topencorpora\n\
             пишут\tписать\tVERB\tVERB,indc,3per,plur,pres\t1\t1\topencorpora\n",
        );
        assert!(partial.analyze("пишет")[0].is_opencorpora());
        assert!(partial.analyze("пишут")[0].is_opencorpora());
        assert_eq!(verb_pair(&partial, "пишкт"), Ok(None));
    }

    #[test]
    fn contextual_keyboard_pairs_never_pick_one_form_even_on_a_full_release() {
        let Some(path) = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE") else {
            return;
        };
        for (supplement, limit) in [(false, 0), (true, 1), (false, 64)] {
            let model = IndexedMorphAnalyzer::open(&path, supplement, limit).unwrap();
            for (source, pair) in [
                ("пишкт", ["пишет", "пишут"]),
                ("плачкт", ["плачет", "плачут"]),
                ("прячкт", ["прячет", "прячут"]),
                ("вяжкт", ["вяжет", "вяжут"]),
                ("режкт", ["режет", "режут"]),
                ("шепчкт", ["шепчет", "шепчут"]),
                ("пляшкт", ["пляшет", "пляшут"]),
                ("стонкт", ["стонет", "стонут"]),
                ("скажкт", ["скажет", "скажут"]),
                ("спишкт", ["спишет", "спишут"]),
                ("прячеи", ["прячем", "прячет"]),
                ("вянеи", ["вянем", "вянет"]),
                ("хнычеи", ["хнычем", "хнычет"]),
            ] {
                assert_eq!(
                    verb_pair(&model, source),
                    Ok(Some(pair.map(str::to_owned))),
                    "{source}"
                );
            }
            for source in [
                "тянкт",  // adjective and short participle readings of тянут
                "везкт",  // different lemma IDs, impersonal reading
                "сыплеи", // short participle
                "пишеи",  // deletion to пиши
                "мажкт",  // distant substitution to мажит
                "машкт",  // third direct neighbour: машки
                "станкт",
                "скачкт",
                "поищт",
                "пишктс",
                "нкжно",
                "пишет",
                "пишут",
                "знаеу",
                "привкт",
                "пишкт2",
                "пишКт",
                "пишkт",
                "пиш_т",
                "пйкт",
            ] {
                assert!(
                    verb_pair(&model, source).ok().flatten().is_none(),
                    "{source}"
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
                ("миунт", "минут", Transposition),
                ("ворпос", "вопрос", Transposition),
                ("докмент", "документ", MissingLetter),
                ("переодчик", "переводчик", MissingLetter),
                ("напоминние", "напоминание", MissingLetter),
                ("докуимент", "документ", ExtraLetter),
                ("фотогрфафию", "фотографию", ExtraLetter),
                ("предпринимателство", "предпринимательство", MissingLetter),
                ("обстоятелство", "обстоятельство", MissingLetter),
                ("отсрочька", "отсрочка", ExtraLetter),
            ] {
                assert_eq!(find(&model, bad), Some((good.to_owned(), kind)), "{bad}");
                assert_eq!(find(&model, good), None, "{good}");
            }
            for word in [
                "поглумит", // поглумитесь, not поглупит
                "поглумите",
                "совещающий",
                "провинила",
                "остатся", // остаться / остаётся
                "пакты",
                "пактеы",
                "склоах",
                "поседний",
                "прилложении",
                "соообщений",
                "договорра",
                "пооезд",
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
