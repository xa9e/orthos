#[derive(serde::Serialize)]
struct DoctorReport {
    orthos_version: &'static str,
    config: DoctorConfigReport,
    rules: DoctorRulesReport,
    morphology: MorphStatusReport,
    requirements: DoctorRequirementsReport,
    morph_installer: DoctorInstallerReport,
}

#[derive(serde::Serialize)]
struct DoctorRequirementsReport {
    require_production: bool,
    require_indexes: bool,
    release: Option<String>,
    satisfied: bool,
}


#[derive(serde::Serialize)]
struct DoctorConfigReport {
    path: Option<String>,
    explicit: bool,
    profile: String,
    fail_on: Option<String>,
    tree_jobs: Option<usize>,
    require_production_morphology: bool,
    require_morphology_indexes: bool,
    morphology_release: Option<String>,
}

#[derive(serde::Serialize)]
struct DoctorInstallerReport {
    backend: &'static str,
    external_tools_required: bool,
}

#[derive(serde::Serialize)]
struct DoctorRulesReport {
    backend: &'static str,
    path: Option<String>,
    rules: usize,
    sources: usize,
    sha256: String,
}

fn doctor_cmd(
    rules: RuleCorpusSource,
    morph_lexicon: Option<PathBuf>,
    config: Option<&LoadedProjectConfig>,
    format: Format,
    require_production: bool,
    require_indexes: bool,
    require_release: Option<String>,
) -> Result<()> {
    let corpus = load_rules_corpus(&rules)?;
    let rules_sha256 = rule_corpus_sha256(&corpus)?;
    if let Some(config) = config {
        validate_project_config_rules_against_corpus(&config.config, &corpus)?;
    }
    let rules_report = match &rules {
        RuleCorpusSource::Embedded => DoctorRulesReport {
            backend: "embedded",
            path: None,
            rules: corpus.rules().len(),
            sources: corpus.sources().len(),
            sha256: rules_sha256.clone(),
        },
        RuleCorpusSource::Directory(path) => DoctorRulesReport {
            backend: "directory",
            path: Some(path.display().to_string()),
            rules: corpus.rules().len(),
            sources: corpus.sources().len(),
            sha256: rules_sha256,
        },
    };
    let morphology = build_morph_status_report(morph_lexicon, true);
    let config_report = DoctorConfigReport {
        path: config.map(|value| value.path.display().to_string()),
        explicit: config.is_some_and(|value| value.explicit),
        profile: config
            .and_then(|value| value.config.profile.clone())
            .unwrap_or_else(|| "default".to_owned()),
        fail_on: config.and_then(|value| value.config.fail_on.clone()),
        tree_jobs: config.and_then(|value| value.config.tree.jobs),
        require_production_morphology: config
            .is_some_and(|value| value.config.morphology.require_production),
        require_morphology_indexes: config
            .is_some_and(|value| value.config.morphology.require_indexes),
        morphology_release: config.and_then(|value| value.config.morphology.release.clone()),
    };
    let required_release = require_release;
    let release_satisfied = required_release
        .as_deref()
        .is_none_or(|required| morphology.release_tag.as_deref() == Some(required));
    let requirements = DoctorRequirementsReport {
        require_production,
        require_indexes,
        release: required_release.clone(),
        satisfied: (!require_production || morphology.production_ready)
            && (!require_indexes || morphology.indexes_ready)
            && release_satisfied,
    };
    let report = DoctorReport {
        orthos_version: env!("CARGO_PKG_VERSION"),
        config: config_report,
        rules: rules_report,
        morphology,
        requirements,
        morph_installer: DoctorInstallerReport {
            backend: "native-rust",
            external_tools_required: false,
        },
    };

    match format {
        Format::Json => outln!("{}", serde_json::to_string_pretty(&report)?),
        Format::Human => print_doctor_human(&report),
    }
    require_morph_status(&report.morphology, require_production, require_indexes)?;
    if let Some(required_release) = required_release.as_deref()
        && report.morphology.release_tag.as_deref() != Some(required_release)
    {
        anyhow::bail!(
            "morphology release mismatch: project requires `{required_release}`, active `{}`; run `orthos morph-install --version {required_release}`",
            report.morphology.release_tag.as_deref().unwrap_or("unversioned")
        );
    }
    Ok(())
}


fn validate_project_config_rules_against_corpus(
    config: &ProjectConfig,
    corpus: &Corpus,
) -> Result<()> {
    let known = corpus
        .rules()
        .iter()
        .map(|rule| rule.id.as_str())
        .collect::<std::collections::HashSet<_>>();
    for (field, values, allow_all) in [
        ("include_rules", &config.include_rules, false),
        ("exclude_rules", &config.exclude_rules, false),
        ("suppress_rules", &config.suppress_rules, true),
    ] {
        for value in values {
            if allow_all && value == "all" {
                continue;
            }
            if !known.contains(value.as_str()) {
                anyhow::bail!(
                    "unknown rule id `{value}` in {field} of project config for the selected rule corpus"
                );
            }
        }
    }
    Ok(())
}

fn print_doctor_human(report: &DoctorReport) {
    outln!("Orthos {}", report.orthos_version);
    outln!(
        "Project config: {}",
        report.config.path.as_deref().unwrap_or("none")
    );
    if report.config.path.is_none() {
        outln!("Project config hint: run `orthos init` to create a fail-closed project policy.");
    }
    outln!("Profile: {}", report.config.profile);
    outln!(
        "Fail on: {}",
        report.config.fail_on.as_deref().unwrap_or("disabled")
    );
    outln!(
        "Tree jobs: {}",
        report
            .config
            .tree_jobs
            .map_or_else(|| "auto (max 8)".to_owned(), |jobs| jobs.to_string())
    );
    outln!(
        "Project morphology policy: production_required={}, indexes_required={}, release={}",
        report.config.require_production_morphology,
        report.config.require_morphology_indexes,
        report.config.morphology_release.as_deref().unwrap_or("any")
    );
    outln!(
        "Doctor requirements: production_required={}, indexes_required={}, release={}, satisfied={}",
        report.requirements.require_production,
        report.requirements.require_indexes,
        report.requirements.release.as_deref().unwrap_or("any"),
        report.requirements.satisfied
    );
    match report.rules.path.as_deref() {
        Some(path) => outln!(
            "Rules: {} ({} rules, {} sources) [{}]",
            report.rules.backend,
            report.rules.rules,
            report.rules.sources,
            path
        ),
        None => outln!(
            "Rules: {} ({} rules, {} sources)",
            report.rules.backend,
            report.rules.rules,
            report.rules.sources
        ),
    }
    outln!("Rule corpus SHA-256: {}", report.rules.sha256);
    outln!("Morphology: {}", report.morphology.backend);
    outln!(
        "Production morphology: {}",
        if report.morphology.production_ready {
            "ready"
        } else {
            "not ready"
        }
    );
    outln!(
        "Native indexes: {}",
        if report.morphology.indexes_ready {
            "ready"
        } else {
            "not ready"
        }
    );
    outln!(
        "Morph installer: {} (external tools required: {})",
        report.morph_installer.backend,
        report.morph_installer.external_tools_required
    );
    outln!("Morphology discovery: {}", report.morphology.discovery);
    outln!("Morphology source: {}", report.morphology.path);
    if let Some(recommendation) = report.morphology.recommendation {
        outln!("Recommendation: {recommendation}");
    }
}
