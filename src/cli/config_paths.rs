fn apply_tree_config(
    tree: &mut TreeInputArgs,
    config: &ProjectTreeConfig,
    config_path: &std::path::Path,
) -> Result<()> {
    let has_cli_selection = !tree.inputs.is_empty()
        || !tree.files_from.is_empty()
        || tree.tracked
        || tree.staged
        || tree.changed_from.is_some();
    if !has_cli_selection && !config.paths.is_empty() {
        let base = config_path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."));
        tree.inputs = config
            .paths
            .iter()
            .map(|path| resolve_configured_tree_path(base, path))
            .collect::<Result<Vec<_>>>()?;
    }
    if tree.extensions.is_empty() && !config.extensions.is_empty() {
        tree.extensions = config.extensions.clone();
    }
    tree.exclude_dirs.extend(config.exclude_dirs.iter().cloned());
    Ok(())
}

fn resolve_configured_tree_path(
    base: &std::path::Path,
    relative: &std::path::Path,
) -> Result<PathBuf> {
    let joined = base.join(relative);
    let canonical = match fs::canonicalize(&joined) {
        Ok(value) => value,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(joined),
        Err(error) => {
            return Err(error)
                .with_context(|| format!("failed to resolve configured tree path {}", joined.display()));
        }
    };
    let canonical_base = fs::canonicalize(base)
        .with_context(|| format!("failed to resolve config directory {}", base.display()))?;
    if !canonical.starts_with(&canonical_base) {
        anyhow::bail!(
            "configured tree path `{}` escapes config directory through a symlink: {}",
            relative.display(),
            canonical.display()
        );
    }
    Ok(joined)
}
