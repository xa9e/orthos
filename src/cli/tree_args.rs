const DEFAULT_TREE_EXTENSIONS: &[&str] = &["md", "txt"];
const DEFAULT_TREE_EXCLUDED_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".venv",
    "vendor",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    ".tox",
    ".nox",
    "dist",
    "build",
    "_build",
];

#[derive(Debug, Clone, clap::Args)]
struct TreeInputArgs {
    /// Files or directories to process. Directory traversal is deterministic.
    inputs: Vec<PathBuf>,
    /// Read additional file/directory paths from this file; use `-` for STDIN. May be repeated.
    #[arg(long = "files-from", value_name = "PATH")]
    files_from: Vec<PathBuf>,
    /// Treat --files-from input as NUL-delimited instead of newline-delimited.
    #[arg(long, requires = "files_from")]
    null: bool,
    /// Select all Git-tracked paths, then apply Orthos extension/exclusion filters.
    #[arg(long, conflicts_with_all = ["inputs", "files_from", "staged", "changed_from"])]
    tracked: bool,
    /// Select staged Git snapshot paths (ACMR); check-tree reads index contents.
    #[arg(long, conflicts_with_all = ["inputs", "files_from", "tracked", "changed_from"])]
    staged: bool,
    /// Select committed paths changed from REF to HEAD; check-tree reads HEAD contents.
    #[arg(
        long,
        value_name = "REF",
        conflicts_with_all = ["inputs", "files_from", "tracked", "staged"]
    )]
    changed_from: Option<String>,
    /// Filename suffixes selected while traversing directories (for example md or ru.md). Explicit files are always included.
    #[arg(long = "extension", value_delimiter = ',', help = "Filename suffixes for traversed directories; default: md,txt")]
    extensions: Vec<String>,
    /// Directory basenames skipped during recursion; values extend the built-in safety exclusions.
    #[arg(long = "exclude-dir", value_delimiter = ',')]
    exclude_dirs: Vec<String>,
    /// Succeed when no files match. By default an empty selection is an error to keep CI fail-closed.
    #[arg(long)]
    allow_empty: bool,
    /// Suppress the normal tree summary written to STDERR.
    #[arg(long)]
    quiet: bool,
}

fn default_tree_jobs() -> usize {
    std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(1)
        .min(8)
}

#[cfg(unix)]
fn tree_path_from_bytes(raw: &[u8], _source: &std::path::Path) -> Result<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    Ok(PathBuf::from(std::ffi::OsString::from_vec(raw.to_vec())))
}

#[cfg(not(unix))]
fn tree_path_from_bytes(raw: &[u8], source: &std::path::Path) -> Result<PathBuf> {
    let value = std::str::from_utf8(raw).map_err(|error| {
        anyhow::anyhow!(
            "tree path list {} is not UTF-8 on this platform: {error}",
            source.display()
        )
    })?;
    Ok(PathBuf::from(value))
}


fn current_git_root() -> Option<PathBuf> {
    let cwd = std::env::current_dir().ok()?;
    let root = cwd
        .ancestors()
        .find(|ancestor| ancestor.join(".git").exists())?;
    Some(fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf()))
}

fn resolve_tree_listed_path(path: PathBuf, git_root: Option<&std::path::Path>) -> PathBuf {
    if path.is_absolute() || path.exists() {
        return path;
    }
    if let Some(root) = git_root {
        let candidate = root.join(&path);
        if candidate.exists() {
            return candidate;
        }
    }
    path
}

fn read_tree_file_lists(tree: &TreeInputArgs) -> Result<Vec<PathBuf>> {
    use std::io::Read;

    let mut inputs = Vec::new();
    let mut stdin_seen = false;
    let git_root = current_git_root();
    for source in &tree.files_from {
        let mut bytes = Vec::new();
        if source == std::path::Path::new("-") {
            if stdin_seen {
                anyhow::bail!("--files-from - may be specified only once");
            }
            stdin_seen = true;
            std::io::stdin()
                .read_to_end(&mut bytes)
                .context("failed to read tree path list from STDIN")?;
        } else {
            bytes = fs::read(source)
                .with_context(|| format!("failed to read tree path list {}", source.display()))?;
        }
        let separator = if tree.null { b'\0' } else { b'\n' };
        for raw in bytes.split(|byte| *byte == separator) {
            let raw = if tree.null {
                raw
            } else {
                raw.strip_suffix(b"\r").unwrap_or(raw)
            };
            if raw.is_empty() {
                continue;
            }
            inputs.push(resolve_tree_listed_path(
                tree_path_from_bytes(raw, source)?,
                git_root.as_deref(),
            ));
        }
    }
    Ok(inputs)
}

fn resolve_tree_files(tree: &TreeInputArgs) -> Result<Vec<PathBuf>> {
    let extension_values: Vec<&str> = if tree.extensions.is_empty() {
        DEFAULT_TREE_EXTENSIONS.to_vec()
    } else {
        tree.extensions.iter().map(String::as_str).collect()
    };
    let suffixes = extension_values
        .into_iter()
        .map(|value| value.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|value| !value.is_empty())
        .collect::<BTreeSet<_>>();
    let mut excluded = DEFAULT_TREE_EXCLUDED_DIRS
        .iter()
        .copied()
        .map(str::to_owned)
        .collect::<BTreeSet<_>>();
    excluded.extend(
        tree.exclude_dirs
            .iter()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty()),
    );
    let listed_inputs = read_tree_file_lists(tree)?;
    let git_inputs = read_tree_git_inputs(tree)?;
    if tree.inputs.is_empty()
        && listed_inputs.is_empty()
        && git_inputs.is_empty()
        && !tree.tracked
        && !tree.staged
        && tree.changed_from.is_none()
        && !tree.allow_empty
    {
        anyhow::bail!(
            "tree selection has no inputs; provide paths, --files-from, --tracked, --staged, --changed-from, or pass --allow-empty"
        );
    }

    let mut files = BTreeSet::new();
    for input in &tree.inputs {
        add_tree_input(input, &suffixes, &excluded, false, &mut files)?;
    }
    for input in &listed_inputs {
        add_tree_input(input, &suffixes, &excluded, true, &mut files)?;
    }
    for input in &git_inputs {
        add_tree_git_input(input, &suffixes, &excluded, tree.tracked, &mut files)?;
    }
    if files.is_empty() && !tree.allow_empty {
        anyhow::bail!(
            "tree selection matched no files; check inputs/extensions/exclusions or pass --allow-empty"
        );
    }
    Ok(files.into_iter().collect())
}
