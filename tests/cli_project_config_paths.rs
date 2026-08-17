use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-config-paths-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

#[test]
fn configured_tree_paths_make_check_tree_no_argument_useful_from_nested_cwd() {
    let root = fixture_dir("default");
    fs::create_dir_all(root.join("docs/nested")).unwrap();
    fs::create_dir_all(root.join("other")).unwrap();
    fs::write(root.join("docs/guide.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("other/not-selected.md"), "слово , тест.\n").unwrap();
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\ntree:\n  paths: [docs]\n  extensions: [md]\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree", "--format", "jsonl", "--morph-lexicon"])
        .arg(demo_morph())
        .current_dir(root.join("docs/nested"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = String::from_utf8(output.stdout).unwrap();
    assert_eq!(rows.lines().count(), 1, "rows={rows}");
    assert!(rows.contains("docs/guide.md"), "rows={rows}");
    assert!(!rows.contains("not-selected.md"));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn explicit_cli_tree_selection_overrides_configured_paths() {
    let root = fixture_dir("override");
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::create_dir_all(root.join("notes")).unwrap();
    fs::write(root.join("docs/default.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("notes/explicit.md"), "слово , тест.\n").unwrap();
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\ntree:\n  paths: [docs]\n  extensions: [md]\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "notes",
            "--format",
            "jsonl",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(output.status.success());
    let rows = String::from_utf8(output.stdout).unwrap();
    assert!(rows.contains("notes/explicit.md"), "rows={rows}");
    assert!(!rows.contains("docs/default.md"), "rows={rows}");

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn configured_tree_paths_also_drive_fix_tree_without_positional_inputs() {
    let root = fixture_dir("fix-default");
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::write(root.join("docs/guide.md"), "слово , тест.\n").unwrap();
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\ntree:\n  paths: [docs]\n  extensions: [md]\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["fix-tree", "--format", "jsonl", "--morph-lexicon"])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = String::from_utf8(output.stdout).unwrap();
    assert!(rows.contains("docs/guide.md"), "rows={rows}");
    assert_eq!(
        fs::read_to_string(root.join("docs/guide.md")).unwrap(),
        "слово , тест.\n"
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn configured_tree_paths_cannot_escape_config_directory() {
    let root = fixture_dir("escape");
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\ntree:\n  paths: [../outside]\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("config-status")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("invalid tree.paths entry"),
        "stderr={stderr}"
    );
    assert!(
        stderr.contains("stay below the config directory"),
        "stderr={stderr}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn config_status_reports_effective_tree_paths() {
    let root = fixture_dir("status");
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\ntree:\n  paths: [docs, README.md]\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["config-status", "--format", "json"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["effective"]["tree_paths"],
        serde_json::json!(["docs", "README.md"])
    );
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn configured_tree_path_cannot_escape_via_symlink() {
    use std::os::unix::fs::symlink;

    let root = fixture_dir("symlink-escape");
    let outside = fixture_dir("outside");
    fs::write(outside.join("outside.md"), "Я незнаю.\n").unwrap();
    symlink(&outside, root.join("docs-link")).unwrap();
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\ntree:\n  paths: [docs-link]\n  extensions: [md]\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree", "--morph-lexicon"])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("escapes config directory through a symlink"),
        "stderr={stderr}"
    );

    fs::remove_dir_all(root).unwrap();
    fs::remove_dir_all(outside).unwrap();
}
