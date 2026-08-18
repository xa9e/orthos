const PROJECT_CONFIG_FILENAME: &str = ".orthos.yaml";

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct ProjectConfig {
    version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fail_on: Option<String>,
    #[serde(default)]
    domains: Vec<String>,
    #[serde(default)]
    severities: Vec<String>,
    #[serde(default)]
    include_rules: Vec<String>,
    #[serde(default)]
    exclude_rules: Vec<String>,
    #[serde(default)]
    suppress_rules: Vec<String>,
    #[serde(default)]
    morphology: ProjectMorphologyConfig,
    #[serde(default)]
    tree: ProjectTreeConfig,
}

#[derive(Debug, Clone, Default, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct ProjectMorphologyConfig {
    #[serde(default)]
    require_production: bool,
    #[serde(default)]
    require_indexes: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    release: Option<String>,
}

#[derive(Debug, Clone, Default, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct ProjectTreeConfig {
    #[serde(default)]
    paths: Vec<PathBuf>,
    #[serde(default)]
    extensions: Vec<String>,
    #[serde(default)]
    exclude_dirs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    jobs: Option<usize>,
}

#[derive(Debug, Clone)]
struct LoadedProjectConfig {
    path: PathBuf,
    config: ProjectConfig,
    explicit: bool,
}

fn load_project_config(explicit: Option<PathBuf>, disabled: bool) -> Result<Option<LoadedProjectConfig>> {
    if disabled {
        return Ok(None);
    }
    let is_explicit = explicit.is_some();
    let path = if let Some(path) = explicit {
        Some(path)
    } else {
        discover_project_config()?
    };
    let Some(path) = path else {
        return Ok(None);
    };
    let raw = fs::read_to_string(&path)
        .with_context(|| format!("failed to read project config {}", path.display()))?;
    let config: ProjectConfig = serde_yaml_ng::from_str(&raw)
        .with_context(|| format!("invalid project config {}", path.display()))?;
    if config.version != 1 {
        anyhow::bail!(
            "unsupported project config version {} in {}; expected version 1",
            config.version,
            path.display()
        );
    }
    if config.tree.jobs == Some(0) {
        anyhow::bail!("invalid tree.jobs in {}; expected an integer >= 1", path.display());
    }
    for configured in &config.tree.paths {
        let unsafe_component = configured.is_absolute()
            || configured.components().any(|component| {
                matches!(
                    component,
                    std::path::Component::ParentDir
                        | std::path::Component::RootDir
                        | std::path::Component::Prefix(_)
                )
            });
        if configured.as_os_str().is_empty() || unsafe_component {
            anyhow::bail!(
                "invalid tree.paths entry `{}` in {}; paths must be non-empty and stay below the config directory",
                configured.display(),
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
    validate_project_config_values(&config, &path)?;
    validate_config_rule_ids("include_rules", &config.include_rules, &path, false)?;
    validate_config_rule_ids("exclude_rules", &config.exclude_rules, &path, false)?;
    validate_config_rule_ids("suppress_rules", &config.suppress_rules, &path, true)?;
    Ok(Some(LoadedProjectConfig {
        path,
        config,
        explicit: is_explicit,
    }))
}

fn discover_project_config() -> Result<Option<PathBuf>> {
    let cwd = std::env::current_dir().context("failed to resolve current directory for project config")?;
    for ancestor in cwd.ancestors() {
        let candidate = ancestor.join(PROJECT_CONFIG_FILENAME);
        if candidate.is_file() {
            return Ok(Some(candidate));
        }
        // A project config outside the enclosing Git worktree must not leak into
        // this repository. `.git` may be either a directory or a worktree file.
        if ancestor.join(".git").exists() {
            break;
        }
    }
    Ok(None)
}

fn apply_project_config(command: &mut Command, loaded: Option<&LoadedProjectConfig>) -> Result<()> {
    let Some(loaded) = loaded else {
        return Ok(());
    };
    let config = &loaded.config;
    match command {
        Command::Check {
            selection,
            suppressions,
            fail_on,
            ..
        }
        | Command::CheckTree {
            selection,
            suppressions,
            fail_on,
            ..
        } => {
            apply_selection_config(selection, config, &loaded.path)?;
            apply_suppression_config(suppressions, config);
            apply_fail_on_config(fail_on, config, &loaded.path)?;
        }
        Command::CheckJsonl(args) => {
            apply_selection_config(&mut args.selection, config, &loaded.path)?;
            apply_suppression_config(&mut args.suppressions, config);
            apply_fail_on_config(&mut args.fail_on, config, &loaded.path)?;
        }
        Command::CheckLines {
            selection,
            suppressions,
            fail_on,
            ..
        } => {
            apply_selection_config(selection, config, &loaded.path)?;
            apply_suppression_config(suppressions, config);
            apply_fail_on_config(fail_on, config, &loaded.path)?;
        }
        Command::Fix(args) => {
            apply_selection_config(&mut args.selection, config, &loaded.path)?;
            apply_suppression_config(&mut args.suppressions, config);
        }
        Command::Debug {
            selection,
            suppressions,
            ..
        } => {
            apply_selection_config(selection, config, &loaded.path)?;
            apply_suppression_config(suppressions, config);
        }
        Command::FixTree {
            selection,
            suppressions,
            ..
        } => {
            apply_selection_config(selection, config, &loaded.path)?;
            apply_suppression_config(suppressions, config);
        }
        Command::Plan { selection, .. }
        | Command::ListRules { selection, .. }
        | Command::TestExamples { selection, .. } => {
            apply_selection_config(selection, config, &loaded.path)?;
        }
        Command::Doctor {
            require_production,
            require_indexes,
            require_release,
            ..
        } => {
            *require_production |= config.morphology.require_production;
            *require_indexes |= config.morphology.require_indexes;
            if require_release.is_none() {
                *require_release = config.morphology.release.clone();
            }
        }
        Command::Validate { .. }
        | Command::Init { .. }
        | Command::ConfigSchema
        | Command::ProtocolSchema
        | Command::MachineInfo
        | Command::ConfigStatus { .. }
        | Command::MorphInstall(..) | Command::Explain(..) | Command::Completions(..)
        | Command::MorphStatus { .. }
        | Command::CompileLexicon { .. }
        | Command::InternalSetMtime { .. } => {}
    }

    match command {
        Command::CheckTree { tree, jobs, .. } => {
            apply_tree_config(tree, &config.tree, &loaded.path)?;
            if jobs.is_none() {
                *jobs = config.tree.jobs;
            }
        }
        Command::FixTree { tree, jobs, .. } => {
            apply_tree_config(tree, &config.tree, &loaded.path)?;
            if jobs.is_none() {
                *jobs = config.tree.jobs;
            }
        }
        _ => {}
    }
    Ok(())
}

fn apply_selection_config(
    selection: &mut RuleSelectionArgs,
    config: &ProjectConfig,
    path: &std::path::Path,
) -> Result<()> {
    if selection.profile.is_none() {
        selection.profile = config
            .profile
            .as_deref()
            .map(|value| parse_config_profile(value, path))
            .transpose()?;
    }
    if selection.domains.is_empty() {
        selection.domains = config
            .domains
            .iter()
            .map(|value| {
                parse_domain(value).map_err(|error| {
                    anyhow::anyhow!("invalid domain in {}: {error}", path.display())
                })
            })
            .collect::<Result<Vec<_>>>()?;
    }
    if selection.severities.is_empty() {
        selection.severities = config
            .severities
            .iter()
            .map(|value| parse_config_rule_severity(value, path))
            .collect::<Result<Vec<_>>>()?;
    }
    if selection.include_rule_ids.is_empty() {
        selection.include_rule_ids.extend(config.include_rules.iter().cloned());
    }
    selection
        .exclude_rule_ids
        .extend(config.exclude_rules.iter().cloned());
    Ok(())
}


fn apply_fail_on_config(
    fail_on: &mut Option<SeverityArg>,
    config: &ProjectConfig,
    path: &std::path::Path,
) -> Result<()> {
    if fail_on.is_none() {
        *fail_on = config
            .fail_on
            .as_deref()
            .map(|value| parse_config_severity(value, path))
            .transpose()?;
    }
    Ok(())
}

fn apply_suppression_config(suppressions: &mut SuppressionArgs, config: &ProjectConfig) {
    suppressions
        .file_rule_ids
        .extend(config.suppress_rules.iter().cloned());
}
