#[derive(Debug, Clone, clap::Args)]
struct MorphInstallArgs {
    #[arg(long, default_value = "morph-cache-v2")]
    version: String,
    /// Override release asset base URL (mirrors/testing).
    #[arg(long)]
    base_url: Option<String>,
    /// Install the cache/index set into DIR instead of the per-user data directory.
    #[arg(long, value_name = "DIR")]
    dest: Option<PathBuf>,
    /// Store/reuse compressed release downloads in DIR.
    #[arg(long, value_name = "DIR")]
    download_cache: Option<PathBuf>,
    /// Install only from already verified compressed downloads; do not use the network.
    #[arg(long, conflicts_with = "base_url")]
    offline: bool,
    /// Reinstall even when the selected production cache and indexes are already ready.
    #[arg(long)]
    force: bool,
}

fn morph_install_cmd(
    version: String,
    base_url: Option<String>,
    destination: Option<PathBuf>,
    download_cache: Option<PathBuf>,
    offline: bool,
    force: bool,
) -> Result<()> {
    validate_morph_release_tag(&version)?;
    let user_install = destination.is_none();
    let installed = match destination {
        Some(directory) => directory.join("opencorpora.bincache"),
        None => user_morph_cache_path().ok_or_else(|| {
            anyhow::anyhow!(
                "per-user morphology path is unavailable; set XDG_DATA_HOME or HOME and retry"
            )
        })?,
    };
    let destination = installed
        .parent()
        .expect("morphology cache path has a parent")
        .to_path_buf();

    let env_base_url = std::env::var(MORPH_BASE_URL_ENV)
        .ok()
        .filter(|value| !value.is_empty());
    let custom_source = !offline && (base_url.is_some() || env_base_url.is_some());
    let base_url = base_url
        .or(env_base_url)
        .unwrap_or_else(|| format!("{MORPH_RELEASE_BASE}/{version}"));
    let download_cache = morph_download_cache_dir(&version, download_cache)?;

    if !force && !custom_source {
        let existing = build_morph_status_report(Some(installed.clone()), true);
        if existing.production_ready
            && existing.indexes_ready
            && existing.release_tag.as_deref() == Some(version.as_str())
        {
            outln!("Production morphology is already installed and indexed.");
            print_morph_status_human(&existing);
            if user_install {
                warn_morph_discovery_overrides();
            }
            return Ok(());
        }
    }

    let installed = install_native_morph_release(
        &destination,
        &download_cache,
        &base_url,
        &version,
        offline,
    )?;
    outln!("installed OpenCorpora morphology cache: {}", installed.display());
    if user_install {
        outln!("per-user cache discovery is automatic for detached/cargo-installed Orthos binaries");
    } else if is_active_checkout_morph_path(&installed) {
        outln!("checkout cache discovery is automatic for this Orthos binary");
    } else {
        outln!(
            "custom destination: set {ORTHOS_MORPH_CACHE_ENV}={} to make normal discovery use it",
            installed.display()
        );
    }
    morph_status_cmd(Some(installed), true, Format::Human, true, true, Some(version))?;
    if user_install {
        warn_morph_discovery_overrides();
    }
    Ok(())
}


fn is_active_checkout_morph_path(path: &std::path::Path) -> bool {
    let candidate = std::env::current_exe().ok().and_then(|executable| {
        discover_resource_from_executable(
            &executable,
            std::path::Path::new(DEFAULT_MORPH_CACHE_PATH),
        )
    });
    match candidate {
        Some(candidate) => same_existing_file(&candidate, path),
        None => false,
    }
}

fn same_existing_file(left: &std::path::Path, right: &std::path::Path) -> bool {
    match (std::fs::canonicalize(left), std::fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

fn morph_download_cache_dir(version: &str, explicit: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(path) = explicit {
        return Ok(path);
    }
    if let Some(path) = nonempty_env_path(MORPH_DOWNLOAD_CACHE_ENV) {
        return Ok(path);
    }
    let root = user_cache_home().ok_or_else(|| {
        anyhow::anyhow!(
            "morphology download cache is unavailable; set XDG_CACHE_HOME, HOME, LOCALAPPDATA, or {MORPH_DOWNLOAD_CACHE_ENV}"
        )
    })?;
    Ok(root.join("orthos").join(version))
}

fn warn_morph_discovery_overrides() {
    if nonempty_env_path(ORTHOS_MORPH_CACHE_ENV).is_some() {
        eprintln!(
            "warning: {ORTHOS_MORPH_CACHE_ENV} is set; normal Orthos discovery will keep using that explicit morphology path instead of the installed per-user cache"
        );
    }
    if nonempty_env_path(ORTHOS_HOME_ENV).is_some() {
        eprintln!(
            "warning: {ORTHOS_HOME_ENV} is set; checkout resources under that root take precedence over the installed per-user morphology cache"
        );
    }
}
