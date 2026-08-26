use orthos::{CheckOptions, Checker, Corpus, Profile, prefix_initial_i_y_suggestion};
use std::path::PathBuf;

const SHIFT_RULE: &str = "ru.orthography.i_y_after_native_prefix";

fn checker() -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    Checker::new(Corpus::load_dir(root.join("rules")).expect("corpus loads"))
}

fn strict_options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

#[test]
fn helper_expands_native_shift_with_reviewed_itog_allomorph() {
    let suggestion = prefix_initial_i_y_suggestion("подитожить").expect("подитожить");
    assert_eq!(suggestion.replacement, "подытожить");
}

#[test]
fn helper_excludes_preserving_foreign_and_false_boundaries() {
    for word in [
        "межынститутский",
        "сверхынтересный",
        "контрыгра",
        "дезынформация",
        "суперынтересный",
        "взимать",
        "континент",
        "разинуть",
        "предисловие",
        "сидр",
    ] {
        assert!(prefix_initial_i_y_suggestion(word).is_none(), "{word}");
    }
}

#[test]
fn checker_keeps_native_shift_coverage_and_adds_itog_family() {
    let result = checker()
        .check_with_options(
            "команда хочет сиграть сцену и затем подитожить результат.",
            &strict_options(),
        )
        .expect("check succeeds");
    let replacements = result
        .into_issues()
        .into_iter()
        .filter(|issue| issue.rule_id == SHIFT_RULE)
        .map(|issue| issue.replacement.expect("safe replacement"))
        .collect::<Vec<_>>();
    assert_eq!(replacements, vec!["сыграть", "подытожить"]);
}

#[test]
fn checker_skips_proper_names_technical_identifiers_mixed_alphabet_and_code() {
    let text = concat!(
        "Бренд Предистория оставим. `разискать`, разискать_v2 и v2_разискать — identifiers; ",
        "разискатьAPI — mixed alphabet."
    );
    let result = checker()
        .check_with_options(text, &strict_options())
        .expect("check succeeds");
    let issues = result
        .into_issues()
        .into_iter()
        .filter(|issue| issue.rule_id == SHIFT_RULE)
        .collect::<Vec<_>>();
    assert!(issues.is_empty(), "unexpected i/y issues: {issues:#?}");
}

#[test]
fn checker_abstains_on_excluded_prefix_classes_even_when_spelling_is_nonstandard() {
    let result = checker()
        .check_with_options(
            "межынститутский сверхынтересный контрыгра дезынформация суперынтересный",
            &strict_options(),
        )
        .expect("check succeeds");
    let issues = result
        .into_issues()
        .into_iter()
        .filter(|issue| issue.rule_id == SHIFT_RULE)
        .collect::<Vec<_>>();
    assert!(issues.is_empty(), "unexpected i/y issues: {issues:#?}");
}
