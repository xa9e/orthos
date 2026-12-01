use orthos::{CheckOptions, Checker, Corpus, Profile, RuleId};
use std::path::PathBuf;

#[test]
fn reviewed_lexical_expansion_produces_exact_replacements() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let checker = Checker::new(Corpus::load_dir(root.join("rules")).unwrap());
    let fixtures = include_str!("../testdata/fixtures/eval/practical_lexical_expansion.tsv");
    for line in fixtures.lines().filter(|line| !line.starts_with('#')) {
        let [rule, bad, good]: [&str; 3] = line.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let mut options = CheckOptions::default();
        options.rule_filter.profile = Profile::Strict;
        options
            .rule_filter
            .include_rule_ids
            .insert(RuleId::new(rule).unwrap());
        let input = format!("Вчера {bad} снова.");
        let issues = checker
            .check_with_options(&input, &options)
            .unwrap()
            .into_issues();
        assert_eq!(issues.len(), 1, "{input}: {issues:?}");
        let issue = &issues[0];
        assert_eq!(&input[issue.span.start..issue.span.end], bad);
        assert_eq!(issue.replacement.as_deref(), Some(good));
        let corrected = format!("Вчера {good} снова.");
        assert!(
            checker
                .check_with_options(&corrected, &options)
                .unwrap()
                .into_issues()
                .is_empty(),
            "{corrected}"
        );
    }
}
