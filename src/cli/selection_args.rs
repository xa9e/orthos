#[derive(Debug, Clone, clap::Args)]
struct RuleSelectionArgs {
    /// Rule profile. Defaults to .orthos.yaml profile when present, otherwise `default`.
    #[arg(long, value_enum)]
    profile: Option<ProfileArg>,
    /// Restrict to domains. Repeat or comma-separate: grammar,punctuation.
    #[arg(long = "domain", value_delimiter = ',', value_parser = parse_domain)]
    domains: Vec<Domain>,
    /// Restrict to severities. Repeat or comma-separate: error,warning,info.
    #[arg(long = "severity", value_delimiter = ',', value_parser = parse_severity)]
    severities: Vec<Severity>,
    /// Restrict to rule ids. Repeat or comma-separate exact ids.
    #[arg(long = "rule-id", value_delimiter = ',')]
    include_rule_ids: Vec<String>,
    /// Exclude rule ids. Repeat or comma-separate exact ids.
    #[arg(long = "exclude-rule", value_delimiter = ',')]
    exclude_rule_ids: Vec<String>,
    /// Override profile by status/default-safety. Values: default-safe, implemented, planned, research.
    #[arg(long = "status", value_delimiter = ',', value_parser = parse_status_filter)]
    statuses: Vec<StatusFilter>,
}

#[derive(Debug, Clone, Default, clap::Args)]
struct SuppressionArgs {
    /// Enable orthos-disable-* directives embedded in text.
    #[arg(long)]
    allow_inline_suppressions: bool,
    /// Suppress a rule for the whole input file. Use exact ids or `all`; repeat or comma-separate.
    #[arg(long = "suppress-rule", value_delimiter = ',')]
    file_rule_ids: Vec<String>,
}
