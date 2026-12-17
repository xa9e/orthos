//! ORTHOS_TEST_PRODUCTION_CACHE=... cargo test --test keyboard_manual_choices -- --include-ignored
use orthos::{
    CheckOptions, Checker, Corpus, MorphAnalyzer, Profile, apply_editor_issue_replacements,
    apply_verified_issue_replacements, morph::IndexedMorphAnalyzer,
};

#[test]
#[ignore = "requires full OpenCorpora and indexes; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn one_proven_range_two_manual_choices_and_no_default_edit() {
    let cache = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").unwrap();
    let analyzer = IndexedMorphAnalyzer::open(cache, false, 1).unwrap();
    assert!(analyzer.has_large_opencorpora());
    let checker = Checker::with_morph_analyzer(Corpus::load_embedded().unwrap(), analyzer);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Chat;
    let source = "🙂 проверка наьираемого текста";
    let result = checker.check_with_options(source, &options).unwrap();
    let [issue] = result.issues() else {
        panic!("{:?}", result.issues());
    };
    assert_eq!(&source[issue.span.start..issue.span.end], "наьираемого");
    assert!(issue.replacement.is_none());
    assert_eq!(issue.message, "Возможно, вы имели в виду:");
    assert_eq!(
        result.checked_issues().review_alternatives(source, 0),
        ["набираемого", "натираемого"],
    );
    assert!(
        result
            .checked_issues()
            .review_alternatives(source, 1)
            .is_empty()
    );
    for stale in [
        "🙂 проверка набираемого текста",
        "🙂 проверка наьираемого листа",
    ] {
        assert!(
            result
                .checked_issues()
                .review_alternatives(stale, 0)
                .is_empty()
        );
    }
    assert_eq!(
        apply_editor_issue_replacements(source, result.checked_issues()).text(),
        source
    );
    assert_eq!(
        apply_verified_issue_replacements(source, result.checked_issues()).text(),
        source
    );
    let wire = serde_json::to_value(issue).unwrap();
    assert!(wire.get("replacement").is_none());
    assert!(wire.get("alternatives").is_none());
    assert_eq!(
        wire["proof"]["conflict"]["expected"],
        serde_json::json!(["набираемого", "натираемого"])
    );
}
