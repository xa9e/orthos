#[derive(Debug, Clone, Default)]
struct ProjectMorphologyPolicy {
    require_production: bool,
    require_indexes: bool,
    release: Option<String>,
    config_path: Option<PathBuf>,
}

fn project_morphology_policy(loaded: Option<&LoadedProjectConfig>) -> ProjectMorphologyPolicy {
    loaded.map_or_else(ProjectMorphologyPolicy::default, |loaded| {
        ProjectMorphologyPolicy {
            require_production: loaded.config.morphology.require_production,
            require_indexes: loaded.config.morphology.require_indexes,
            release: loaded.config.morphology.release.clone(),
            config_path: Some(loaded.path.clone()),
        }
    })
}

fn enforce_morphology_policy_for_source(
    morph_lexicon: Option<PathBuf>,
    include_curated_supplement: bool,
    policy: &ProjectMorphologyPolicy,
) -> Result<()> {
    if !policy.require_production && !policy.require_indexes && policy.release.is_none() {
        return Ok(());
    }
    let report = build_morph_status_report(morph_lexicon, include_curated_supplement);
    require_morph_status(
        &report,
        policy.require_production,
        policy.require_indexes,
    )
    .and_then(|()| {
        if let Some(required_release) = policy.release.as_deref()
            && report.release_tag.as_deref() != Some(required_release)
        {
            anyhow::bail!(
                "morphology release mismatch: required `{required_release}`, active `{}`",
                report.release_tag.as_deref().unwrap_or("unversioned")
            );
        }
        Ok(())
    })
    .with_context(|| match policy.config_path.as_deref() {
        Some(path) => format!(
            "project morphology policy from {} is not satisfied",
            path.display()
        ),
        None => "project morphology policy is not satisfied".to_owned(),
    })
}

fn enforce_project_morphology_policy(
    command: &Command,
    loaded: Option<&LoadedProjectConfig>,
) -> Result<()> {
    let policy = project_morphology_policy(loaded);
    if !policy.require_production && !policy.require_indexes && policy.release.is_none() {
        return Ok(());
    }

    let source = match command {
        Command::Fix(args) => Some((
            args.morph_lexicon.clone(),
            !args.no_curated_morph_supplement,
        )),
        Command::CheckJsonl(args) => Some((
            args.morph_lexicon.clone(),
            !args.no_curated_morph_supplement,
        )),
        Command::Check {
            morph_lexicon,
            no_curated_morph_supplement,
            ..
        }
        | Command::CheckLines {
            morph_lexicon,
            no_curated_morph_supplement,
            ..
        }
        | Command::Debug {
            morph_lexicon,
            no_curated_morph_supplement,
            ..
        }
        | Command::TestExamples {
            morph_lexicon,
            no_curated_morph_supplement,
            ..
        } => Some((morph_lexicon.clone(), !*no_curated_morph_supplement)),
        // Tree commands defer policy until after path resolution so an
        // intentional `--allow-empty` shard does not require morphology.
        Command::CheckTree { .. }
        | Command::FixTree { .. }
        // Doctor receives the same policy through its explicit requirement flags
        // in apply_project_config and prints its full report before failing.
        | Command::Doctor { .. }
        | Command::Plan { .. }
        | Command::ListRules { .. }
        | Command::ConfigStatus { .. }
        | Command::Validate { .. }
        | Command::Init { .. }
        | Command::ConfigSchema
        | Command::ProtocolSchema
        | Command::MachineInfo
        | Command::MorphInstall(..) | Command::Explain(..) | Command::Completions(..)
        | Command::MorphStatus { .. }
        | Command::CompileLexicon { .. }
        | Command::InternalSetMtime { .. } => None,
    };
    let Some((morph_lexicon, include_curated_supplement)) = source else {
        return Ok(());
    };
    enforce_morphology_policy_for_source(morph_lexicon, include_curated_supplement, &policy)
}
