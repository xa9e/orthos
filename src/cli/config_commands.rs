#[derive(serde::Serialize)]
struct ProjectConfigStatusReport<'a> {
    path: Option<String>,
    loaded: bool,
    explicit: bool,
    config: Option<&'a ProjectConfig>,
    defaults: ProjectConfigDefaults,
    effective: EffectiveProjectConfig,
}

#[derive(serde::Serialize)]
struct EffectiveProjectConfig {
    profile: String,
    fail_on: Option<String>,
    domains: Vec<String>,
    severities: Vec<String>,
    include_rules: Vec<String>,
    exclude_rules: Vec<String>,
    suppress_rules: Vec<String>,
    morphology_require_production: bool,
    morphology_require_indexes: bool,
    morphology_release: Option<String>,
    tree_paths: Vec<String>,
    tree_extensions: Vec<String>,
    tree_exclude_dirs: Vec<String>,
    tree_jobs: usize,
}

#[derive(serde::Serialize)]
struct ProjectConfigDefaults {
    profile: &'static str,
    tree_extensions: &'static [&'static str],
    tree_exclude_dirs: &'static [&'static str],
    tree_jobs: &'static str,
}

fn display_config_list(values: &[String], empty: &str) -> String {
    if values.is_empty() {
        empty.to_owned()
    } else {
        values.join(",")
    }
}

fn effective_project_config(loaded: Option<&LoadedProjectConfig>) -> EffectiveProjectConfig {
    let config = loaded.map(|value| &value.config);
    let tree = config.map(|value| &value.tree);
    let tree_extensions = tree
        .filter(|tree| !tree.extensions.is_empty())
        .map(|tree| {
            tree.extensions
                .iter()
                .map(|value| value.trim().trim_start_matches('.').to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_else(|| DEFAULT_TREE_EXTENSIONS.iter().map(|value| (*value).to_owned()).collect());
    let mut tree_exclude_dirs = DEFAULT_TREE_EXCLUDED_DIRS
        .iter()
        .map(|value| (*value).to_owned())
        .collect::<BTreeSet<_>>();
    if let Some(tree) = tree {
        tree_exclude_dirs.extend(
            tree.exclude_dirs
                .iter()
                .map(|value| value.trim().to_owned()),
        );
    }
    EffectiveProjectConfig {
        profile: config
            .and_then(|value| value.profile.clone())
            .unwrap_or_else(|| "default".to_owned()),
        fail_on: config.and_then(|value| value.fail_on.clone()),
        domains: config.map_or_else(Vec::new, |value| value.domains.clone()),
        severities: config.map_or_else(Vec::new, |value| value.severities.clone()),
        include_rules: config.map_or_else(Vec::new, |value| value.include_rules.clone()),
        exclude_rules: config.map_or_else(Vec::new, |value| value.exclude_rules.clone()),
        suppress_rules: config.map_or_else(Vec::new, |value| value.suppress_rules.clone()),
        morphology_require_production: config
            .is_some_and(|value| value.morphology.require_production),
        morphology_require_indexes: config
            .is_some_and(|value| value.morphology.require_indexes),
        morphology_release: config.and_then(|value| value.morphology.release.clone()),
        tree_paths: tree.map_or_else(Vec::new, |value| {
            value.paths.iter().map(|path| path.display().to_string()).collect()
        }),
        tree_extensions,
        tree_exclude_dirs: tree_exclude_dirs.into_iter().collect(),
        tree_jobs: tree.and_then(|value| value.jobs).unwrap_or_else(default_tree_jobs),
    }
}

fn config_status_cmd(loaded: Option<&LoadedProjectConfig>, format: Format) -> Result<()> {
    let defaults = ProjectConfigDefaults {
        profile: "default",
        tree_extensions: DEFAULT_TREE_EXTENSIONS,
        tree_exclude_dirs: DEFAULT_TREE_EXCLUDED_DIRS,
        tree_jobs: "auto (max 8)",
    };
    let report = ProjectConfigStatusReport {
        path: loaded.map(|value| value.path.display().to_string()),
        loaded: loaded.is_some(),
        explicit: loaded.is_some_and(|value| value.explicit),
        config: loaded.map(|value| &value.config),
        defaults,
        effective: effective_project_config(loaded),
    };
    match format {
        Format::Json => outln!("{}", serde_json::to_string_pretty(&report)?),
        Format::Human => {
            if let Some(loaded) = loaded {
                outln!("Project config: {}", loaded.path.display());
                outln!("Config source: {}", if loaded.explicit { "explicit --config" } else { "discovered" });
                outln!("Version: {}", loaded.config.version);
                outln!(
                    "Profile: {}",
                    loaded.config.profile.as_deref().unwrap_or("default")
                );
                outln!(
                    "Fail on: {}",
                    loaded.config.fail_on.as_deref().unwrap_or("disabled")
                );
                let extensions = if loaded.config.tree.extensions.is_empty() {
                    "md,txt".to_owned()
                } else {
                    loaded.config.tree.extensions.join(",")
                };
                outln!("Domains: {}", display_config_list(&loaded.config.domains, "all"));
                outln!(
                    "Include rules: {}",
                    display_config_list(&loaded.config.include_rules, "all")
                );
                outln!(
                    "Exclude rules: {}",
                    display_config_list(&loaded.config.exclude_rules, "none")
                );
                outln!(
                    "Suppress rules: {}",
                    display_config_list(&loaded.config.suppress_rules, "none")
                );
                outln!(
                    "Tree paths: {}",
                    if loaded.config.tree.paths.is_empty() {
                        "CLI required".to_owned()
                    } else {
                        loaded
                            .config
                            .tree
                            .paths
                            .iter()
                            .map(|path| path.display().to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    }
                );
                outln!("Tree extensions: {extensions}");
                outln!(
                    "Tree extra excludes: {}",
                    display_config_list(&loaded.config.tree.exclude_dirs, "none")
                );
                outln!(
                    "Tree jobs: {}",
                    loaded
                        .config
                        .tree
                        .jobs
                        .map_or_else(|| "auto (max 8)".to_owned(), |jobs| jobs.to_string())
                );
            } else {
                outln!("Project config: none");
            }
            outln!("Effective profile: {}", report.effective.profile);
            outln!(
                "Effective fail on: {}",
                report.effective.fail_on.as_deref().unwrap_or("disabled")
            );
            outln!(
                "Effective domains: {}",
                display_config_list(&report.effective.domains, "all")
            );
            outln!(
                "Effective severities: {}",
                display_config_list(&report.effective.severities, "all")
            );
            outln!(
                "Effective include rules: {}",
                display_config_list(&report.effective.include_rules, "all")
            );
            outln!(
                "Effective exclude rules: {}",
                display_config_list(&report.effective.exclude_rules, "none")
            );
            outln!(
                "Effective suppress rules: {}",
                display_config_list(&report.effective.suppress_rules, "none")
            );
            outln!(
                "Effective production morphology required: {}",
                report.effective.morphology_require_production
            );
            outln!(
                "Effective morphology indexes required: {}",
                report.effective.morphology_require_indexes
            );
            outln!(
                "Effective morphology release: {}",
                report.effective.morphology_release.as_deref().unwrap_or("any")
            );
            outln!(
                "Effective tree paths: {}",
                display_config_list(&report.effective.tree_paths, "CLI required")
            );
            outln!(
                "Effective tree extensions: {}",
                report.effective.tree_extensions.join(",")
            );
            outln!(
                "Effective tree excludes: {}",
                report.effective.tree_exclude_dirs.join(",")
            );
            outln!("Effective tree jobs: {}", report.effective.tree_jobs);
        }
    }
    Ok(())
}
