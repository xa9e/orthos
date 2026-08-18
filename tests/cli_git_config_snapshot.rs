use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn root(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-config-snapshot-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

fn demo() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn git(root: &std::path::Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn init(root: &std::path::Path) {
    git(root, &["init", "-q"]);
    git(
        root,
        &["config", "user.email", "orthos-test@example.invalid"],
    );
    git(root, &["config", "user.name", "Orthos Test"]);
}

#[test]
fn staged_mode_rejects_worktree_policy_that_differs_from_index_snapshot() {
    let root = root("staged-mismatch");
    init(&root);
    fs::write(root.join(".orthos.yaml"), "version: 1\nprofile: default\n").unwrap();
    fs::write(root.join("doc.md"), "Я незнаю.\n").unwrap();
    git(&root, &["add", ".orthos.yaml", "doc.md"]);
    fs::write(root.join(".orthos.yaml"), "version: 1\nprofile: strict\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree", "--staged", "--morph-lexicon"])
        .arg(demo())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("differs from the Git index snapshot")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn changed_from_rejects_uncommitted_policy_drift_from_head_snapshot() {
    let root = root("head-mismatch");
    init(&root);
    fs::write(root.join(".orthos.yaml"), "version: 1\nprofile: default\n").unwrap();
    fs::write(root.join("doc.md"), "Базовый текст.\n").unwrap();
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "base"]);
    git(&root, &["tag", "orthos-policy-base"]);
    fs::write(root.join("doc.md"), "Я незнаю.\n").unwrap();
    git(&root, &["add", "doc.md"]);
    git(&root, &["commit", "-qm", "docs change"]);
    fs::write(root.join(".orthos.yaml"), "version: 1\nprofile: strict\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--changed-from",
            "orthos-policy-base",
            "--morph-lexicon",
        ])
        .arg(demo())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("differs from the committed HEAD snapshot")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn explicit_config_is_an_intentional_snapshot_policy_override() {
    let root = root("explicit");
    init(&root);
    fs::write(root.join(".orthos.yaml"), "version: 1\nprofile: default\n").unwrap();
    fs::write(root.join("doc.md"), "Я незнаю.\n").unwrap();
    git(&root, &["add", ".orthos.yaml", "doc.md"]);
    fs::write(root.join(".orthos.yaml"), "version: 1\nprofile: strict\n").unwrap();
    fs::write(root.join("policy.yaml"), "version: 1\nprofile: strict\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--staged",
            "--config",
            "policy.yaml",
            "--format",
            "jsonl",
            "--morph-lexicon",
        ])
        .arg(demo())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!output.stdout.is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn staged_check_rejects_snapshot_config_missing_from_worktree() {
    let root = root("staged-config-missing");
    init(&root);
    fs::write(root.join(".orthos.yaml"), "version: 1\nprofile: default\n").unwrap();
    fs::write(root.join("doc.md"), "Я незнаю.\n").unwrap();
    git(&root, &["add", ".orthos.yaml", "doc.md"]);
    fs::remove_file(root.join(".orthos.yaml")).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree", "--staged", "--morph-lexicon"])
        .arg(demo())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("exists in the Git index snapshot"),
        "stderr={stderr}"
    );
    assert!(
        stderr.contains("missing from the working tree"),
        "stderr={stderr}"
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn changed_from_rejects_head_config_missing_from_worktree() {
    let root = root("head-config-missing");
    init(&root);
    fs::write(root.join(".orthos.yaml"), "version: 1\nprofile: default\n").unwrap();
    fs::write(root.join("doc.md"), "Базовый текст.\n").unwrap();
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "base"]);
    git(&root, &["tag", "orthos-missing-config-base"]);
    fs::write(root.join("doc.md"), "Я незнаю.\n").unwrap();
    git(&root, &["add", "doc.md"]);
    git(&root, &["commit", "-qm", "change"]);
    fs::remove_file(root.join(".orthos.yaml")).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--changed-from",
            "orthos-missing-config-base",
            "--morph-lexicon",
        ])
        .arg(demo())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("exists in the committed HEAD snapshot"),
        "stderr={stderr}"
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn snapshot_config_absence_is_quiet_for_no_config_machine_runs() {
    let root = root("quiet-no-config");
    init(&root);
    fs::write(root.join("doc.md"), "Текст  с пробелом.\n").unwrap();
    git(&root, &["add", "doc.md"]);

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--staged",
            "--no-config",
            "--quiet",
            "--format",
            "jsonl",
            "--morph-lexicon",
        ])
        .arg(demo())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(serde_json::from_slice::<serde_json::Value>(&output.stdout).is_ok());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn no_config_overrides_policy_present_only_in_staged_snapshot() {
    let root = root("no-config-snapshot-override");
    init(&root);
    fs::write(root.join(".orthos.yaml"), "version: 1\nprofile: default\n").unwrap();
    fs::write(root.join("doc.md"), "Текст  с пробелом.\n").unwrap();
    git(&root, &["add", ".orthos.yaml", "doc.md"]);
    fs::remove_file(root.join(".orthos.yaml")).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--staged",
            "--no-config",
            "--quiet",
            "--format",
            "jsonl",
            "--morph-lexicon",
        ])
        .arg(demo())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(serde_json::from_slice::<serde_json::Value>(&output.stdout).is_ok());
    fs::remove_dir_all(root).unwrap();
}
