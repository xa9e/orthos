use orthos::{
    CheckOptions, Checker, Corpus, Profile, prefix_final_z_s_suggestion,
    prefix_initial_i_y_suggestion,
};
use std::path::PathBuf;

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
fn prefix_helpers_keep_positive_coverage_with_proven_boundaries() {
    for (bad, good) in [
        ("разсказать", "рассказать"),
        ("расбить", "разбить"),
        ("безсмертный", "бессмертный"),
    ] {
        let suggestion = prefix_final_z_s_suggestion(bad).expect(bad);
        assert_eq!(suggestion.replacement, good, "{bad}");
    }

    for (bad, good) in [
        ("предистория", "предыстория"),
        ("сиграть", "сыграть"),
        ("разискать", "разыскать"),
        ("безидейный", "безыдейный"),
    ] {
        let suggestion = prefix_initial_i_y_suggestion(bad).expect(bad);
        assert_eq!(suggestion.replacement, good, "{bad}");
    }
}

#[test]
fn prefix_helpers_abstain_on_lexical_and_preserving_prefix_lookalikes() {
    for word in [
        "расист",
        "сидеть",
        "сидр",
        "синий",
        "взимать",
        "межинститутский",
        "сверхинтересный",
    ] {
        assert!(prefix_initial_i_y_suggestion(word).is_none(), "{word}");
    }
    assert!(prefix_final_z_s_suggestion("расист").is_none());
}

#[test]
fn checker_emits_i_y_only_for_proven_boundaries() {
    let result = checker()
        .check_with_options(
            "Он хочет сиграть, потом сидеть. В бокале сидр. Это сверхинтересный межинститутский проект.",
            &strict_options(),
        )
        .expect("check succeeds");
    let issues = result.into_issues();
    let i_y_issues = issues
        .iter()
        .filter(|issue| issue.rule_id == "ru.orthography.i_y_after_native_prefix")
        .collect::<Vec<_>>();

    assert_eq!(i_y_issues.len(), 1, "unexpected i/y issues: {issues:#?}");
    assert_eq!(i_y_issues[0].replacement.as_deref(), Some("сыграть"));
}
