fn tree_path_metadata(
    path: &std::path::Path,
    required: bool,
) -> Result<Option<std::fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Ok(None),
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if !required && error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("failed to inspect {}", path.display())),
    }
}

fn tree_file_selected(
    path: &std::path::Path,
    suffixes: &BTreeSet<String>,
    excluded_dirs: &BTreeSet<String>,
) -> bool {
    tree_list_file_is_selected(path, suffixes, excluded_dirs)
}

fn add_tree_git_input(
    path: &std::path::Path,
    suffixes: &BTreeSet<String>,
    excluded_dirs: &BTreeSet<String>,
    inspect_worktree: bool,
    files: &mut BTreeSet<PathBuf>,
) -> Result<()> {
    if !tree_file_selected(path, suffixes, excluded_dirs) {
        return Ok(());
    }
    if !inspect_worktree {
        // Staged/changed-from selectors already filtered Git object modes and
        // later read an index/HEAD snapshot. Do not let unrelated worktree
        // type changes alter what that immutable snapshot selection means.
        files.insert(path.to_path_buf());
        return Ok(());
    }
    let Some(metadata) = tree_path_metadata(path, false)? else {
        return Ok(());
    };
    // `--tracked` reads working-tree contents; never follow a symlink or recurse
    // through a gitlink/submodule directory reported as one tracked entry.
    if metadata.is_file() {
        files.insert(path.to_path_buf());
    }
    Ok(())
}

fn add_tree_input(
    input: &std::path::Path,
    suffixes: &BTreeSet<String>,
    excluded_dirs: &BTreeSet<String>,
    filtered_file: bool,
    files: &mut BTreeSet<PathBuf>,
) -> Result<()> {
    if input.is_file() {
        if !filtered_file || tree_list_file_is_selected(input, suffixes, excluded_dirs) {
            files.insert(input.to_path_buf());
        }
        return Ok(());
    }
    if input.is_dir() {
        if !filtered_file || !tree_path_has_excluded_component(input, excluded_dirs) {
            collect_tree_files(input, suffixes, excluded_dirs, files)?;
        }
        return Ok(());
    }
    anyhow::bail!(
        "tree input does not exist or is not a regular file/directory: {}",
        input.display()
    )
}

fn tree_list_file_is_selected(
    path: &std::path::Path,
    suffixes: &BTreeSet<String>,
    excluded_dirs: &BTreeSet<String>,
) -> bool {
    let filename_matches = path
        .file_name()
        .map(|value| value.to_string_lossy())
        .is_some_and(|name| tree_filename_matches(&name, suffixes));
    filename_matches && !tree_path_has_excluded_component(path, excluded_dirs)
}

fn tree_path_has_excluded_component(
    path: &std::path::Path,
    excluded_dirs: &BTreeSet<String>,
) -> bool {
    let cwd = std::env::current_dir().ok();
    let relative = cwd
        .as_deref()
        .and_then(|cwd| path.strip_prefix(cwd).ok())
        .or_else(|| {
            current_git_root()
                .as_deref()
                .and_then(|root| path.strip_prefix(root).ok())
        })
        .unwrap_or(path);
    relative.components().any(|component| {
        let std::path::Component::Normal(name) = component else {
            return false;
        };
        name.to_str()
            .is_some_and(|name| excluded_dirs.contains(name))
    })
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
