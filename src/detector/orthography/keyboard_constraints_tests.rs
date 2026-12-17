#[cfg(test)]
mod keyboard_constraint_tests {
    use super::*;
    use crate::lexical_lattice::Support::{Incompatible, Supported, Unknown};
    use crate::morph::{
        IndexedMorphAnalyzer, MorphAnalysis, MorphFeatures, MorphLexicon, Number, Person,
    };

    #[test]
    fn requires_the_full_lexicon_and_a_controller() {
        let demo = MorphLexicon::demo();
        let analysis = AnalysisContext::new("он пишкт", &demo);
        let ctx = DetectorContext::new(&analysis);
        for index in [0, 1, 2, usize::MAX] {
            assert!(keyboard_verb_context(&ctx, index).is_none());
        }
    }

    #[test]
    fn support_is_existential_but_rejection_requires_complete_evidence() {
        let subject = KeyboardVerbContext {
            controller: Span::new(0, "он".len()),
            agreement: (Person::Third, Number::Singular),
        };
        let reading = |tags| {
            MorphAnalysis::new("x", "x", PartOfSpeech::Verb, MorphFeatures::parse(tags))
                .with_dictionary_refs(None, None, Some("opencorpora".into()))
        };
        let sg = reading("indc|pres|3per|sing");
        let pl = reading("indc|pres|3per|plur");
        let first = reading("indc|pres|1per|sing");
        assert_eq!(subject.verb_support(&[]), Unknown);
        assert_eq!(subject.verb_support(&[first, pl.clone()]), Incompatible);
        let mut mixed = [sg.clone(), pl.clone(), pl.clone()];
        assert_eq!(subject.verb_support(&mixed), Supported);
        mixed.reverse();
        assert_eq!(subject.verb_support(&mixed), Supported);
        for tag in [
            "indc|pres|3per",
            "indc|pres|plur",
            "indc|past|3per|plur",
            "indc|pres|3per|plur|Impe",
            "impr|pres|3per|plur",
            "indc|pres|3per|plur|infn",
        ] {
            assert_eq!(
                subject.verb_support(&[pl.clone(), reading(tag)]),
                Unknown,
                "{tag}"
            );
            assert_eq!(
                subject.verb_support(&[reading(tag), sg.clone()]),
                Unknown,
                "{tag}"
            );
        }
        let mut project = sg;
        project.source_id = Some("project.extra".into());
        assert_eq!(
            subject.verb_support(std::slice::from_ref(&project)),
            Unknown
        );
        assert_eq!(subject.verb_support(&[pl, project]), Unknown);
    }

    #[test]
    fn occurrence_evidence_on_full_opencorpora_if_requested() {
        let Some(path) = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE") else {
            return;
        };
        for (supplement, limit) in [(false, 0), (true, 1), (false, 64)] {
            let model = IndexedMorphAnalyzer::open(&path, supplement, limit).unwrap();
            let text = "🙂 Он пишкт, они пишкт, а она пишкт";
            let analysis = AnalysisContext::new(text, &model);
            let ctx = DetectorContext::new(&analysis);
            for (index, subject, sg, pl) in [
                (1, "Он", Supported, Incompatible),
                (3, "они", Incompatible, Supported),
                (6, "она", Supported, Incompatible),
            ] {
                let proof = keyboard_verb_context(&ctx, index).unwrap();
                assert_eq!(&text[proof.controller.start..proof.controller.end], subject);
                assert_eq!(proof.classify(&ctx, "пишет"), sg);
                assert_eq!(proof.classify(&ctx, "пишут"), pl);
                assert_eq!(proof.classify(&ctx, "скажет"), sg);
                assert_eq!(proof.classify(&ctx, "скажут"), pl);
                for word in [
                    "пишкт",
                    "набираемого",
                    "натираемого",
                    "везёт",
                    "тянут",
                    "спит",
                    "летим",
                    "писал",
                ] {
                    assert_eq!(proof.classify(&ctx, word), Unknown, "{word}");
                }
            }
            for (subject, verb) in [("Ты", "пишешь"), ("мы", "пишем"), ("вы", "пишете")]
            {
                let message = format!("{subject}\u{a0}пишкт");
                let analysis = AnalysisContext::new(&message, &model);
                let ctx = DetectorContext::new(&analysis);
                let proof = keyboard_verb_context(&ctx, 1).unwrap();
                assert_eq!(proof.classify(&ctx, verb), Supported);
                assert_eq!(proof.classify(&ctx, "пишет"), Incompatible);
                assert_eq!(proof.classify(&ctx, "пишут"), Incompatible);
            }
            for text in [
                "пишкт",
                "его пишкт",
                "они уже пишкт",
                "он, пишкт",
                "он\nпишкт",
                "он\u{2028}пишкт",
                "он\u{200b} пишкт",
                "оН пишкт",
                "она и он пишкт",
                "Петя или он пишкт",
                "ты, она пишкт",
                "про он пишкт",
                "@он пишкт",
                "#они пишкт",
                "api.он пишкт",
                "пример: «он пишкт»",
                "так пишется «он пишкт»",
                "написано: « он пишкт»",
                "сказал он пишкт",
                "он                                 пишкт",
            ] {
                let analysis = AnalysisContext::new(text, &model);
                let ctx = DetectorContext::new(&analysis);
                let index = ctx.word_tokens().len() - 1;
                assert!(keyboard_verb_context(&ctx, index).is_none(), "{text}");
            }
            model.check_health().unwrap();
        }
    }
}
