#[derive(Debug, Clone, clap::Args)]
struct TreeInputArgs {
    /// Files or directories to process. Directory traversal is deterministic.
    #[arg(required = true)]
    inputs: Vec<PathBuf>,
    /// Filename suffixes selected while traversing directories (for example md or ru.md). Explicit files are always included.
    #[arg(long = "extension", value_delimiter = ',', default_value = "md,txt")]
    extensions: Vec<String>,
    /// Directory basenames skipped during recursion; values extend the built-in safety exclusions.
    #[arg(
        long = "exclude-dir",
        value_delimiter = ',',
        default_value = ".git,target,node_modules,.venv,vendor"
    )]
    exclude_dirs: Vec<String>,
}

fn resolve_tree_files(tree: &TreeInputArgs) -> Result<Vec<PathBuf>> {
    let suffixes = tree
        .extensions
        .iter()
        .map(|value| value.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|value| !value.is_empty())
        .collect::<BTreeSet<_>>();
    let excluded = tree
        .exclude_dirs
        .iter()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .collect::<BTreeSet<_>>();
    let mut files = BTreeSet::new();
    for input in &tree.inputs {
        if input.is_file() {
            files.insert(input.clone());
            continue;
        }
        if input.is_dir() {
            collect_tree_files(input, &suffixes, &excluded, &mut files)?;
            continue;
        }
        anyhow::bail!("tree input does not exist or is not a regular file/directory: {}", input.display());
    }
    Ok(files.into_iter().collect())
}

fn collect_tree_files(
    dir: &std::path::Path,
    suffixes: &BTreeSet<String>,
    excluded: &BTreeSet<String>,
    out: &mut BTreeSet<PathBuf>,
) -> Result<()> {
    let mut entries = fs::read_dir(dir)
        .with_context(|| format!("failed to read directory {}", dir.display()))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let metadata = fs::symlink_metadata(&path)
            .with_context(|| format!("failed to inspect {}", path.display()))?;
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            if !excluded.contains(&name) {
                collect_tree_files(&path, suffixes, excluded, out)?;
            }
            continue;
        }
        if metadata.is_file() && tree_filename_matches(&name, suffixes) {
            out.insert(path);
        }
    }
    Ok(())
}

fn tree_filename_matches(name: &str, suffixes: &BTreeSet<String>) -> bool {
    if suffixes.is_empty() {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    suffixes.iter().any(|suffix| {
        lower == *suffix || lower.ends_with(&format!(".{suffix}"))
    })
}
