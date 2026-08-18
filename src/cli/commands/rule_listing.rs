fn list_rules_cmd(
    rules: RuleCorpusSource,
    all: bool,
    format: Format,
    selection: RuleSelectionArgs,
) -> Result<()> {
    let corpus = load_rules_corpus(&rules)?;
    let options = check_options(selection, SuppressionArgs::default())?;
    validate_check_options(&corpus, &options)?;
    let mut selected: Vec<&Rule> = corpus
        .rules()
        .iter()
        .filter(|rule| list_rule_matches(rule, all, &options.rule_filter))
        .collect();
    selected.sort_by(|left, right| left.id.cmp(&right.id));

    match format {
        Format::Human => {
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
        }
        Format::Json => {
            let rows = selected
                .into_iter()
                .map(|rule| {
                    serde_json::json!({
                        "rule_id": rule.id,
                        "domain": rule.domain,
                        "severity": rule.severity,
                        "status": rule.status,
                        "detector_kind": rule.detector.kind(),
                        "required_capabilities": rule.requires,
                        "profile_visibility": profile_visibility(rule),
                        "title": rule.title,
                    })
                })
                .collect::<Vec<_>>();
            outln!("{}", serde_json::to_string_pretty(&rows)?);
        }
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
