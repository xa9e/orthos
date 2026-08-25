use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
use std::path::PathBuf;

fn checker() -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    Checker::with_morph_lexicon(corpus, MorphLexicon::demo())
}

fn strict_options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

#[test]
fn direct_speech_colon_seed_detects_only_proven_question_or_exclamation_reply() {
    let checker = checker();
    for (text, should_fire) in [
        ("Он спросил «Готово?»", true),
        ("Она крикнула «Стой!»", true),
        ("Он сказал «Я приду».", true),
        ("Он спросил: «Готово?»", false),
        ("Он сказал «спасибо».", false),
        ("Он сказал «новый сервер».", false),
        ("Он сказал «Война и мир».", false),
        ("Он прочитал «Кто виноват?».", false),
        ("Он\nспросил «Готово?»", false),
    ] {
        let result = checker.check_with_options(text, &strict_options()).unwrap();
        let issues = result
            .issues()
            .iter()
            .filter(|issue| {
                issue.rule_id == "ru.punctuation.direct_speech_colon_question_exclamation_basic"
            })
            .collect::<Vec<_>>();
        assert_eq!(!issues.is_empty(), should_fire, "{text}: {issues:?}");
        if should_fire {
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
            assert_eq!(issues[0].replacement.as_deref(), Some(": "));
            assert!(
                issues[0]
                    .proof
                    .as_ref()
                    .is_some_and(|proof| proof.is_actionable())
            );
        }
    }
}
