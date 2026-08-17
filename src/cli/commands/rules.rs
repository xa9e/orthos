fn plan_cmd(rules: RuleCorpusSource, format: Format, selection: RuleSelectionArgs) -> Result<()> {
    let corpus = load_rules_corpus(&rules)?;
    let options = check_options(selection, SuppressionArgs::default())?;
    validate_check_options(&corpus, &options)?;
    let checker = Checker::new(corpus);
    let summary = checker.execution_plan_summary(&options);

    match format {
        Format::Json => outln!("{}", serde_json::to_string_pretty(&summary)?),
        Format::Human => print_plan_summary(&summary),
    }

    Ok(())
}

fn list_rules_cmd(rules: RuleCorpusSource, all: bool, selection: RuleSelectionArgs) -> Result<()> {
    let corpus = load_rules_corpus(&rules)?;
    let options = check_options(selection, SuppressionArgs::default())?;
    validate_check_options(&corpus, &options)?;
    let mut selected: Vec<&Rule> = corpus
        .rules()
        .iter()
        .filter(|rule| list_rule_matches(rule, all, &options.rule_filter))
        .collect();
    selected.sort_by(|left, right| left.id.cmp(&right.id));

    for rule in selected {
        outln!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            rule.id,
            rule.domain,
            rule.severity,
            rule.status,
            rule.detector.kind(),
            join_capabilities(&rule.requires),
            profile_visibility(rule),
            rule.title
        );
    }
    Ok(())
}


fn list_rule_matches(rule: &Rule, all: bool, filter: &orthos::RuleFilter) -> bool {
    if !all {
        return filter.matches(rule);
    }

    if filter.exclude_rule_ids.contains(&rule.id) {
        return false;
    }
    if !filter.include_rule_ids.is_empty() && !filter.include_rule_ids.contains(&rule.id) {
        return false;
    }
    if !filter.domains.is_empty() && !filter.domains.contains(&rule.domain) {
        return false;
    }
    if !filter.severities.is_empty() && !filter.severities.contains(&rule.severity) {
        return false;
    }
    if !filter.statuses.is_empty() && !filter.statuses.iter().any(|status| status.matches(rule)) {
        return false;
    }

    true
}

fn validate_cmd(rules: RuleCorpusSource) -> Result<()> {
    let corpus = load_rules_corpus(&rules)?;
    let checker = Checker::new(corpus.clone());
    checker.detector_registry().validate()?;
    outln!("Corpus OK: {} rules, {} sources", corpus.rules().len(), corpus.sources().len());
    let mut detector_counts: Vec<_> = corpus.rules_by_detector().into_iter().collect();
    detector_counts.sort_by(|left, right| left.0.cmp(right.0));
    for (kind, count) in detector_counts {
        outln!("  {kind}: {count}");
    }
    Ok(())
}

fn test_examples_cmd(
    rules: RuleCorpusSource,
    morph_lexicon: Option<PathBuf>,
    include_curated_supplement: bool,
    cross_rule_valid: bool,
    selection: RuleSelectionArgs,
) -> Result<()> {
    let corpus = load_rules_corpus(&rules)?;
    let selection_checker = Checker::new(corpus.clone());
    let mut options = check_options(selection, SuppressionArgs::default())?;
    validate_check_options(&corpus, &options)?;
    if is_unconstrained_default_profile(&options) {
        options.rule_filter.profile = Profile::Strict;
    }
    let selected_rules = selection_checker.selected_rules(&options).cloned().collect::<Vec<_>>();
    let example_text = selected_rules
        .iter()
        .flat_map(|rule| rule.examples.invalid.iter().chain(rule.examples.valid.iter()))
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    let requested_forms = morph_forms_for_text(&example_text);
    let checker = if morph_lexicon.is_some() {
        checker_from_corpus_and_morph(
            corpus,
            morph_lexicon,
            include_curated_supplement,
            Some(&requested_forms),
        )?
    } else {
        Checker::new(corpus)
    };
    let mut failures = Vec::new();

    for rule in selected_rules {
        let rule_options = options_for_single_example_rule(&options, &rule.id);
        for text in &rule.examples.invalid {
            let result = checker.check_with_options(text, &rule_options)?;
            if !result.issues().iter().any(|issue| issue.rule_id == rule.id) {
                failures.push(format!("{}: invalid example was not detected: {}", rule.id, text));
            }
        }
        for text in &rule.examples.valid {
            let valid_options = if cross_rule_valid { &options } else { &rule_options };
            let result = checker.check_with_options(text, valid_options)?;
            if cross_rule_valid {
                failures.extend(cross_rule_valid_failures(rule.id.as_str(), text, result.issues()));
            } else if result.issues().iter().any(|issue| issue.rule_id == rule.id) {
                failures.push(format!("{}: valid example triggered the rule: {}", rule.id, text));
            }
        }
    }

    if failures.is_empty() {
        outln!("All selected rule examples passed.");
        return Ok(());
    }

    for failure in &failures {
        eprintln!("FAIL: {failure}");
    }
    anyhow::bail!("{} embedded example tests failed", failures.len())
}


fn cross_rule_valid_failures(owner_rule_id: &str, text: &str, issues: &[orthos::Issue]) -> Vec<String> {
    issues
        .iter()
        .filter(|issue| cross_rule_issue_applies_to_example(text, issue))
        .map(|issue| {
            format!(
                "{owner_rule_id}: valid example triggered {} at {}..{}: {text}",
                issue.rule_id, issue.span.start, issue.span.end
            )
        })
        .collect()
}

fn cross_rule_issue_applies_to_example(text: &str, issue: &orthos::Issue) -> bool {
    const SENTENCE_BOUNDARY_RULES: [&str; 2] = [
        "ru.orthography.sentence_initial_capital",
        "ru.punctuation.sentence_terminal",
    ];
    if !SENTENCE_BOUNDARY_RULES.contains(&issue.rule_id.as_str()) {
        return true;
    }
    example_is_sentence_like(text)
}

fn example_is_sentence_like(text: &str) -> bool {
    text.trim_end()
        .chars()
        .rev()
        .find(|character| !matches!(character, '»' | '”' | '’' | '"' | ')' | ']' | '}'))
        .is_some_and(|character| matches!(character, '.' | '!' | '?' | '…'))
}

fn options_for_single_example_rule(options: &CheckOptions, rule_id: &orthos::RuleId) -> CheckOptions {
    let mut rule_options = options.clone();
    rule_options.rule_filter.include_rule_ids = BTreeSet::from([rule_id.clone()]);
    rule_options
}


fn is_unconstrained_default_profile(options: &CheckOptions) -> bool {
    options.rule_filter.profile == Profile::Default
        && options.rule_filter.domains.is_empty()
        && options.rule_filter.severities.is_empty()
        && options.rule_filter.include_rule_ids.is_empty()
        && options.rule_filter.exclude_rule_ids.is_empty()
        && options.rule_filter.statuses.is_empty()
}


#[cfg(test)]
mod test_examples_command_tests {
    use super::*;

    #[test]
    fn cross_rule_valid_failure_names_owner_and_fired_rule() {
        let issue = orthos::Issue {
            rule_id: orthos::RuleId::new("ru.test.fired_rule").unwrap(),
            severity: Severity::Warning,
            message: "x".to_owned(),
            span: orthos::Span::new(2, 5),
            start: orthos::Position { line: 1, column: 2 },
            end: orthos::Position { line: 1, column: 5 },
            replacement: None,
            suggestion: None,
            explanation: None,
            source_refs: Vec::new(),
            excerpt: "text".to_owned(),
            proof: None,
        };

        let failures = cross_rule_valid_failures("ru.test.owner_rule", "valid text", &[issue]);

        assert_eq!(failures.len(), 1);
        assert!(failures[0].contains("ru.test.owner_rule"));
        assert!(failures[0].contains("ru.test.fired_rule"));
        assert!(failures[0].contains("2..5"));
    }

    #[test]
    fn cross_rule_valid_ignores_sentence_boundary_rules_for_fragments_only() {
        let issue = |rule_id: &str| orthos::Issue {
            rule_id: orthos::RuleId::new(rule_id).unwrap(),
            severity: Severity::Warning,
            message: "x".to_owned(),
            span: orthos::Span::new(0, 0),
            start: orthos::Position { line: 1, column: 1 },
            end: orthos::Position { line: 1, column: 1 },
            replacement: None,
            suggestion: None,
            explanation: None,
            source_refs: Vec::new(),
            excerpt: String::new(),
            proof: None,
        };
        let boundary_issues = [
            issue("ru.orthography.sentence_initial_capital"),
            issue("ru.punctuation.sentence_terminal"),
        ];

        assert!(cross_rule_valid_failures("owner", "два дома", &boundary_issues).is_empty());
        assert!(cross_rule_valid_failures("owner", "# План\n- пункт", &boundary_issues).is_empty());
        assert_eq!(
            cross_rule_valid_failures("owner", "Это предложение.", &boundary_issues).len(),
            2
        );
        assert_eq!(
            cross_rule_valid_failures("owner", "Он спросил: «готово?»", &boundary_issues).len(),
            2
        );
    }

    #[test]
    fn single_rule_example_options_preserve_filters_and_target_one_rule() {
        let mut options = CheckOptions::default();
        options.rule_filter.profile = Profile::Strict;
        options.rule_filter.domains.insert(Domain::Grammar);
        options.rule_filter.include_rule_ids.insert(orthos::RuleId::new("ru.test.old_rule").unwrap());
        options.rule_filter.exclude_rule_ids.insert(orthos::RuleId::new("ru.test.excluded_rule").unwrap());

        let rule_options = options_for_single_example_rule(&options, &orthos::RuleId::new("ru.test.target_rule").unwrap());

        assert_eq!(
            rule_options.rule_filter.include_rule_ids,
            BTreeSet::from([orthos::RuleId::new("ru.test.target_rule").unwrap()])
        );
        assert_eq!(rule_options.rule_filter.profile, Profile::Strict);
        assert_eq!(rule_options.rule_filter.domains, BTreeSet::from([Domain::Grammar]));
        assert_eq!(
            rule_options.rule_filter.exclude_rule_ids,
            BTreeSet::from([orthos::RuleId::new("ru.test.excluded_rule").unwrap()])
        );
    }
}
