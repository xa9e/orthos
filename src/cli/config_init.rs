const STARTER_PROJECT_CONFIG: &str = "version: 1
profile: default
fail_on: warning

morphology:
  require_production: true
  require_indexes: true
  release: morph-cache-v2

tree:
  paths: [.]
  extensions: [md, txt]
";


fn default_project_config_path() -> Result<PathBuf> {
    let cwd = std::env::current_dir().context("failed to resolve current directory for project init")?;
    for ancestor in cwd.ancestors() {
        if ancestor.join(".git").exists() {
            return Ok(ancestor.join(PROJECT_CONFIG_FILENAME));
        }
    }
    Ok(cwd.join(PROJECT_CONFIG_FILENAME))
}

fn init_project_config(path: Option<PathBuf>) -> Result<()> {
    let path = path.unwrap_or(default_project_config_path()?);
    match fs::symlink_metadata(&path) {
        Ok(_) => anyhow::bail!(
            "refusing to overwrite existing project config {}; edit it directly or choose --path",
            path.display()
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(error)
                .with_context(|| format!("failed to inspect project config {}", path.display()));
        }
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create config directory {}", parent.display()))?;
    }
    use std::io::Write as _;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                anyhow::anyhow!(
                    "refusing to overwrite existing project config {}; edit it directly or choose --path",
                    path.display()
                )
            } else {
                anyhow::Error::new(error)
                    .context(format!("failed to create project config {}", path.display()))
            }
        })?;
    file.write_all(STARTER_PROJECT_CONFIG.as_bytes())
        .with_context(|| format!("failed to write project config {}", path.display()))?;
    file.flush()
        .with_context(|| format!("failed to flush project config {}", path.display()))?;
    outln!("Created {}", path.display());
    outln!("Next: orthos morph-install && orthos doctor && orthos check-tree");
    Ok(())
}
