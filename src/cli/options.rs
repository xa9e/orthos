fn check_options(selection: RuleSelectionArgs, suppressions: SuppressionArgs) -> Result<CheckOptions> {
    Ok(CheckOptions {
        rule_filter: orthos::RuleFilter {
            profile: selection.profile.unwrap_or(ProfileArg::Default).into(),
            domains: to_set(selection.domains),
            severities: to_set(selection.severities),
            include_rule_ids: normalized_rule_id_set(selection.include_rule_ids)?,
            exclude_rule_ids: normalized_rule_id_set(selection.exclude_rule_ids)?,
            statuses: to_set(selection.statuses),
        },
        suppressions: SuppressionOptions {
            inline_enabled: suppressions.allow_inline_suppressions,
            file_rule_ids: normalized_string_set(suppressions.file_rule_ids),
        },
        collect_timings: false,
        execution_strategy: ExecutionStrategy::default(),
        debug: DebugOptions::default(),
    })
}

fn join_capabilities(capabilities: &[orthos::Capability]) -> String {
    if capabilities.is_empty() {
        return "-".to_owned();
    }
    capabilities
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn profile_visibility(rule: &Rule) -> &'static str {
    if rule.is_default_safe() {
        "default-safe"
    } else if rule.status == orthos::RuleStatus::Implemented {
        "strict"
    } else {
        "non-executable"
    }
}

fn format_skipped_reason(reason: &SkippedRuleReason) -> String {
    match reason {
        SkippedRuleReason::UnknownDetectorKind(kind) => format!("unknown detector kind `{kind}`"),
        SkippedRuleReason::MissingCapabilities(capabilities) => {
            format!("missing capabilities: {}", join_capabilities(capabilities))
        }
    }
}

fn to_set<T: Ord>(values: Vec<T>) -> BTreeSet<T> {
    values.into_iter().collect()
}

fn normalized_rule_id_set(values: Vec<String>) -> Result<BTreeSet<orthos::RuleId>> {
    values
        .into_iter()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .map(|value| {
            orthos::RuleId::new(value.clone())
                .map_err(|error| anyhow::anyhow!("invalid rule id `{value}`: {error}"))
        })
        .collect()
}

fn normalized_string_set(values: Vec<String>) -> BTreeSet<String> {
    values
        .into_iter()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .collect()
}

fn parse_domain(value: &str) -> std::result::Result<Domain, String> {
    value.parse()
}

fn parse_severity(value: &str) -> std::result::Result<Severity, String> {
    value.parse()
}

fn parse_status_filter(value: &str) -> std::result::Result<StatusFilter, String> {
    match value.trim().replace('_', "-").as_str() {
        "default-safe" => Ok(StatusFilter::DefaultSafe),
        "implemented" => Ok(StatusFilter::Implemented),
        "planned" => Ok(StatusFilter::Planned),
        "research" => Ok(StatusFilter::Research),
        other => Err(format!(
            "unknown status filter `{other}`; expected default-safe, implemented, planned, or research"
        )),
    }
}


fn parse_positive_usize(value: &str) -> std::result::Result<usize, String> {
    let parsed = value
        .parse::<usize>()
        .map_err(|_| format!("invalid positive integer `{value}`"))?;
    if parsed == 0 {
        return Err("value must be at least 1".to_owned());
    }
    Ok(parsed)
}

fn validate_check_options(corpus: &Corpus, options: &CheckOptions) -> Result<()> {
    let known_ids = corpus
        .rules()
        .iter()
        .map(|rule| &rule.id)
        .collect::<std::collections::HashSet<_>>();
    for rule_id in options
        .rule_filter
        .include_rule_ids
        .iter()
        .chain(options.rule_filter.exclude_rule_ids.iter())
    {
        if !known_ids.contains(rule_id) {
            anyhow::bail!("unknown rule id `{rule_id}` for the selected rule corpus");
        }
    }

    let known_strings = corpus
        .rules()
        .iter()
        .map(|rule| rule.id.as_str())
        .collect::<std::collections::HashSet<_>>();
    for rule_id in &options.suppressions.file_rule_ids {
        if rule_id != "all" && !known_strings.contains(rule_id.as_str()) {
            anyhow::bail!(
                "unknown suppressed rule id `{rule_id}` for the selected rule corpus"
            );
        }
    }
    Ok(())
}
