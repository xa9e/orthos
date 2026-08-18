fn project_config_snapshot_mode(command: &Command) -> Option<(&'static str, &'static str)> {
    match command {
        Command::CheckTree { tree, .. } if tree.staged => Some((":", "Git index")),
        Command::CheckTree { tree, .. } if tree.changed_from.is_some() => {
            Some(("HEAD:", "committed HEAD"))
        }
        _ => None,
    }
}

fn git_snapshot_path_exists(
    root: &std::path::Path,
    path: &std::path::Path,
    prefix: &str,
) -> Result<bool> {
    let relative = path.strip_prefix(root).with_context(|| {
        format!(
            "snapshot path {} is outside Git worktree {}",
            path.display(),
            root.display()
        )
    })?;
    let mut command = std::process::Command::new("git");
    command.arg("-C").arg(root);
    match prefix {
        ":" => {
            command.args(["ls-files", "--cached", "--stage", "-z", "--"]).arg(relative);
        }
        "HEAD:" => {
            command.args(["ls-tree", "-z", "--name-only", "HEAD", "--"]).arg(relative);
        }
        _ => anyhow::bail!("unsupported Git snapshot prefix {prefix:?}"),
    }
    let output = command
        .output()
        .with_context(|| format!("failed to inspect Git snapshot path {}", path.display()))?;
    if !output.status.success() {
        anyhow::bail!(
            "failed to inspect Git snapshot path {}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(!output.stdout.is_empty())
}

fn discover_project_config_in_snapshot(
    root: &std::path::Path,
    prefix: &str,
) -> Result<Option<PathBuf>> {
    let cwd = std::env::current_dir().context("failed to resolve current directory for snapshot config")?;
    for ancestor in cwd.ancestors() {
        if ancestor.strip_prefix(root).is_err() {
            break;
        }
        let candidate = ancestor.join(PROJECT_CONFIG_FILENAME);
        if git_snapshot_path_exists(root, &candidate, prefix)? {
            return Ok(Some(candidate));
        }
        if ancestor == root {
            break;
        }
    }
    Ok(None)
}

fn validate_project_config_snapshot(
    command: &Command,
    loaded: Option<&LoadedProjectConfig>,
) -> Result<()> {
    let Some((prefix, label)) = project_config_snapshot_mode(command) else {
        return Ok(());
    };
    let Some(root) = current_git_root() else {
        return Ok(());
    };

    let Some(loaded) = loaded else {
        if let Some(snapshot_path) = discover_project_config_in_snapshot(&root, prefix)? {
            anyhow::bail!(
                "project config {} exists in the {label} snapshot but is missing from the working tree; restore it so Orthos can apply the same policy as the text snapshot, or use an explicit --config/--no-config override",
                snapshot_path.display()
            );
        }
        return Ok(());
    };
    if loaded.explicit {
        return Ok(());
    }
    if loaded.path.strip_prefix(&root).is_err() {
        // A discovered config outside the enclosing repository should already be
        // impossible, but keep this defensive boundary explicit.
        return Ok(());
    }

    let worktree = fs::read_to_string(&loaded.path).with_context(|| {
        format!("failed to re-read project config {}", loaded.path.display())
    })?;
    let snapshot = read_git_snapshot_document(&root, &loaded.path, prefix).with_context(|| {
        format!(
            "project config {} is not available in the {label} snapshot",
            loaded.path.display()
        )
    })?;
    if worktree != snapshot {
        anyhow::bail!(
            "project config {} differs from the {label} snapshot; stage/restore the config so the lint policy matches the text snapshot, or use an explicit --config/--no-config override",
            loaded.path.display()
        );
    }
    Ok(())
}
