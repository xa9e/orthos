fn validate_project_config_values(config: &ProjectConfig, path: &std::path::Path) -> Result<()> {
    if let Some(profile) = config.profile.as_deref() {
        parse_config_profile(profile, path)?;
    }
    if let Some(severity) = config.fail_on.as_deref() {
        parse_config_severity(severity, path)?;
    }
    for domain in &config.domains {
        parse_domain(domain).map_err(|error| {
            anyhow::anyhow!("invalid domain in {}: {error}", path.display())
        })?;
    }
    for extension in &config.tree.extensions {
        let value = extension.trim().trim_start_matches('.');
        if value.is_empty() || value.contains('/') || value.contains('\\') {
            anyhow::bail!(
                "invalid tree extension `{extension}` in {}; expected a basename extension such as `md`",
                path.display()
            );
        }
    }
    for excluded in &config.tree.exclude_dirs {
        let value = excluded.trim();
        if value.is_empty()
            || value == "."
            || value == ".."
            || value.contains('/')
            || value.contains('\\')
        {
            anyhow::bail!(
                "invalid tree exclude dir `{excluded}` in {}; expected one directory basename",
                path.display()
            );
        }
    }
    if config.morphology.require_indexes && !config.morphology.require_production {
        anyhow::bail!(
            "invalid morphology policy in {}; require_indexes requires require_production: true",
            path.display()
        );
    }
    if config.morphology.release.is_some() && !config.morphology.require_production {
        anyhow::bail!(
            "invalid morphology policy in {}; release requires require_production: true",
            path.display()
        );
    }
    if let Some(release) = config.morphology.release.as_deref()
        && (release.is_empty()
            || release.len() > 128
            || release.starts_with('.')
            || release.contains("..")
            || !release
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')))
    {
        anyhow::bail!(
            "invalid morphology.release in {}; expected a safe release tag",
            path.display()
        );
    }
    Ok(())
}

fn validate_config_rule_ids(
    field: &str,
    values: &[String],
    path: &std::path::Path,
    allow_all: bool,
) -> Result<()> {
    for value in values {
        if allow_all && value == "all" {
            continue;
        }
        orthos::RuleId::new(value.clone()).map_err(|error| {
            anyhow::anyhow!(
                "invalid rule id `{value}` in {field} of {}: {error}",
                path.display()
            )
        })?;
    }
    Ok(())
}
