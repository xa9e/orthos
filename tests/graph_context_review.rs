//! ORTHOS_TEST_PRODUCTION_CACHE=... cargo test --test graph_context_review -- --include-ignored
use orthos::{
    CheckOptions, Checker, Corpus, MorphAnalyzer, Profile, apply_editor_issue_replacements,
    apply_verified_issue_replacements, morph::IndexedMorphAnalyzer,
};

#[test]
#[ignore = "requires full OpenCorpora and indexes; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn the_same_spelling_has_distinct_review_winners_and_never_an_automatic_fix() {
    let cache = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").unwrap();
    let analyzer = IndexedMorphAnalyzer::open(cache, false, 1).unwrap();
    assert!(analyzer.has_large_opencorpora());
    let checker = Checker::with_morph_analyzer(Corpus::load_embedded().unwrap(), analyzer);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Chat;
    for (source, expected, edits) in [
        (
            "🙂 он пишкт. они пишкт",
            "🙂 он пишет. они пишут",
            ["пишет", "пишут"],
        ),
        (
            "они пишкт. он пишкт",
            "они пишут. он пишет",
            ["пишут", "пишет"],
        ),
    ] {
        let checked = checker.check_with_options(source, &options).unwrap();
        let selected: Vec<_> = checked
            .issues()
            .iter()
            .filter(|i| {
                i.proof
                    .as_ref()
                    .and_then(|p| p.conflict())
                    .is_some_and(|c| c.kind == "keyboard_neighbor_subject_agreement")
            })
            .collect();
        assert_eq!(selected.len(), 2, "{:?}", checked.issues());
        for (issue, expected) in selected.iter().zip(edits) {
            assert_eq!(&source[issue.span.start..issue.span.end], "пишкт");
            assert_eq!(issue.replacement.as_deref(), Some(expected));
            assert!(issue.proof.as_ref().unwrap().is_review_only());
        }
        assert_eq!(
            apply_verified_issue_replacements(source, checked.checked_issues()).text(),
            source
        );
        assert_eq!(
            apply_editor_issue_replacements(source, checked.checked_issues()).text(),
            expected
        );
        let stale = source.replacen("пишкт", "пишем", 1);
        assert_eq!(
            apply_editor_issue_replacements(&stale, checked.checked_issues()).text(),
            &stale
        );
    }
}
