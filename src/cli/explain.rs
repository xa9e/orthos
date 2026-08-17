fn rule_id_edit_distance(left: &str, right: &str) -> usize {
    let right = right.chars().collect::<Vec<_>>();
    let mut previous = (0..=right.len()).collect::<Vec<_>>();
    for (left_index, left_char) in left.chars().enumerate() {
        let mut current = Vec::with_capacity(right.len() + 1);
        current.push(left_index + 1);
        for (right_index, right_char) in right.iter().enumerate() {
            let substitution = previous[right_index] + usize::from(left_char != *right_char);
            let insertion = current[right_index] + 1;
            let deletion = previous[right_index + 1] + 1;
            current.push(substitution.min(insertion).min(deletion));
        }
        previous = current;
    }
    previous[right.len()]
}

fn unknown_rule_error(corpus: &Corpus, query: &str) -> anyhow::Error {
    let mut candidates = corpus
        .rules()
        .iter()
        .map(|rule| {
            let id = rule.id.to_string();
            (rule_id_edit_distance(query, &id), id)
        })
        .collect::<Vec<_>>();
    candidates.sort();
    let threshold = 3usize.max(query.chars().count() / 8);
    let closest = candidates
        .into_iter()
        .filter(|(distance, _)| *distance <= threshold)
        .take(3)
        .map(|(_, id)| id)
        .collect::<Vec<_>>();
    if closest.is_empty() {
        anyhow::anyhow!("unknown rule id `{query}`; use `orthos list-rules --all` to inspect available ids")
    } else {
        anyhow::anyhow!(
            "unknown rule id `{query}`; closest: {}",
            closest.join(", ")
        )
    }
}

fn explain_rule_cmd(args: ExplainArgs) -> Result<()> {
    let corpus = load_rules_corpus(&resolve_rules_source(args.rules))?;
    let rule_id = orthos::RuleId::new(args.rule_id.clone())?;
    let rule = corpus
        .rules()
        .iter()
        .find(|rule| rule.id == rule_id)
        .ok_or_else(|| unknown_rule_error(&corpus, &args.rule_id))?;

    match args.format {
        Format::Json => {
            let mut rule_value = serde_json::to_value(rule)?;
            rule_value["examples"] = serde_json::Value::Array(rule_examples_json(rule));
            let value = serde_json::json!({
                "rule": rule_value,
                "detector_kind": rule.detector.kind(),
                "default_safe": rule.is_default_safe(),
            });
            outln!("{}", serde_json::to_string_pretty(&value)?);
        }
        Format::Human => print_rule_explanation(rule),
    }
    Ok(())
}

fn rule_examples_json(rule: &Rule) -> Vec<serde_json::Value> {
    rule.examples
        .invalid
        .iter()
        .map(|text| serde_json::json!({"polarity": "invalid", "text": text}))
        .chain(
            rule.examples
                .valid
                .iter()
                .map(|text| serde_json::json!({"polarity": "valid", "text": text})),
        )
        .collect()
}

fn print_rule_explanation(rule: &Rule) {
    outln!("{} — {}", rule.id, rule.title);
    outln!("Domain: {}", rule.domain);
    outln!("Severity: {}", rule.severity);
    outln!("Status: {}", rule.status);
    outln!("Detector: {}", rule.detector.kind());
    outln!(
        "Default-safe: {}",
        if rule.is_default_safe() { "yes" } else { "no" }
    );
    if !rule.source_refs.is_empty() {
        outln!("Source refs: {}", rule.source_refs.join(", "));
    }
    if rule.examples.invalid.is_empty() && rule.examples.valid.is_empty() {
        outln!("Examples: none");
        return;
    }
    outln!("Examples:");
    for text in &rule.examples.invalid {
        outln!("  [invalid] {text}");
    }
    for text in &rule.examples.valid {
        outln!("  [valid] {text}");
    }
}
