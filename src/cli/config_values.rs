fn parse_config_profile(value: &str, path: &std::path::Path) -> Result<ProfileArg> {
    ProfileArg::from_str(value, true).map_err(|_| {
        anyhow::anyhow!(
            "invalid profile `{value}` in {}; expected default, chat, strict, typography-only, or grammar-research",
            path.display()
        )
    })
}


fn parse_config_rule_severity(value: &str, path: &std::path::Path) -> Result<Severity> {
    parse_severity(value).map_err(|error| {
        anyhow::anyhow!(
            "invalid severity `{value}` in {}: {error}",
            path.display()
        )
    })
}

fn parse_config_severity(value: &str, path: &std::path::Path) -> Result<SeverityArg> {
    SeverityArg::from_str(value, true).map_err(|_| {
        anyhow::anyhow!(
            "invalid fail_on `{value}` in {}; expected info, warning, or error",
            path.display()
        )
    })
}
