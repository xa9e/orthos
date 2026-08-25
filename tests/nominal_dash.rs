use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
use std::path::PathBuf;

fn checker() -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    Checker::with_morph_lexicon(
        Corpus::load_dir(root.join("rules")).expect("corpus loads"),
        MorphLexicon::demo(),
    )
}

#[test]
fn inanimate_proper_nominal_dash_seed_is_narrow_and_actionable() {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    let checker = checker();
    for (text, should_fire) in [
        ("Москва столица России.", true),
        ("Волга река.", true),
        ("Москва — столица России.", false),
        ("Он инженер.", false),
        ("Москва не столица России.", false),
        ("Москва столица России и культурный центр страны.", false),
    ] {
        let result = checker.check_with_options(text, &options).unwrap();
        let issues = result
            .issues()
            .iter()
            .filter(|issue| {
                issue.rule_id == "ru.punctuation.dash_inanimate_proper_nominal_predicate_basic"
            })
            .collect::<Vec<_>>();
        assert_eq!(!issues.is_empty(), should_fire, "{text}: {issues:?}");
        if should_fire {
            assert_eq!(issues[0].replacement.as_deref(), Some(" — "));
            assert!(
                issues[0]
                    .proof
                    .as_ref()
                    .is_some_and(|proof| proof.is_actionable())
            );
        }
    }
}
