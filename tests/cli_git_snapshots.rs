use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-git-snapshot-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn sha256(text: &str) -> String {
    use sha2::Digest as _;
    format!("{:x}", sha2::Sha256::digest(text.as_bytes()))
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

fn init_git(root: &std::path::Path) {
    git(root, &["init", "-q"]);
    git(
        root,
        &["config", "user.email", "orthos-test@example.invalid"],
    );
    git(root, &["config", "user.name", "Orthos Test"]);
}

#[test]
fn staged_selection_checks_index_content_not_unstaged_worktree_edits() {
    let root = fixture_dir("staged-content");
    init_git(&root);
    fs::write(root.join("doc.md"), "Базовый текст.\n").unwrap();
    git(&root, &["add", "doc.md"]);
    git(&root, &["commit", "-qm", "base"]);

    fs::write(root.join("doc.md"), "Я незнаю.\n").unwrap();
    git(&root, &["add", "doc.md"]);
    // Unstaged working tree is clean, but the index still contains the error.
    fs::write(root.join("doc.md"), "Исправленный рабочий текст.\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--staged",
            "--format",
            "jsonl",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let row: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(row["content_sha256"], sha256("Я незнаю.\n"));
    assert_ne!(
        row["content_sha256"],
        sha256("Исправленный рабочий текст.\n")
    );
    assert!(row["issues"].as_array().unwrap().iter().any(|issue| {
        issue["rule_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("ru.orthography.ne_"))
    }));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn changed_from_checks_head_snapshot_not_uncommitted_worktree_edits() {
    let root = fixture_dir("head-content");
    init_git(&root);
    fs::write(root.join("doc.md"), "Базовый текст.\n").unwrap();
    git(&root, &["add", "doc.md"]);
    git(&root, &["commit", "-qm", "base"]);
    git(&root, &["tag", "orthos-base-content"]);

    fs::write(root.join("doc.md"), "Я незнаю.\n").unwrap();
    git(&root, &["add", "doc.md"]);
    git(&root, &["commit", "-qm", "bad committed text"]);
    // Working tree fixes it, but PR-style mode is explicitly a committed diff.
    fs::write(root.join("doc.md"), "Исправленный рабочий текст.\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--changed-from",
            "orthos-base-content",
            "--format",
            "jsonl",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let row: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(row["content_sha256"], sha256("Я незнаю.\n"));
    assert_ne!(
        row["content_sha256"],
        sha256("Исправленный рабочий текст.\n")
    );
    assert!(row["issues"].as_array().unwrap().iter().any(|issue| {
        issue["rule_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("ru.orthography.ne_"))
    }));

    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn git_selection_skips_tracked_symlink_documents() {
    use std::os::unix::fs::symlink;

    let root = fixture_dir("symlink");
    init_git(&root);
    fs::write(root.join("real.md"), "Чистый текст.\n").unwrap();
    fs::write(root.join("outside.txt"), "Я незнаю.\n").unwrap();
    symlink(root.join("outside.txt"), root.join("linked.md")).unwrap();
    git(&root, &["add", "real.md", "linked.md"]);
    git(&root, &["commit", "-qm", "tracked regular and symlink"]);

    for selector in ["--tracked", "--staged"] {
        if selector == "--staged" {
            // Touch and stage the symlink entry so it is part of the staged path set.
            fs::remove_file(root.join("linked.md")).unwrap();
            symlink(root.join("real.md"), root.join("linked.md")).unwrap();
            git(&root, &["add", "linked.md"]);
        }
        let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args([
                "check-tree",
                selector,
                "--allow-empty",
                "--format",
                "jsonl",
                "--morph-lexicon",
            ])
            .arg(demo_morph())
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}: {}",
            selector,
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(
            !stdout.contains("linked.md"),
            "selector={selector} stdout={stdout}"
        );
    }

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn changed_from_missing_ref_suggests_fetching_ci_history() {
    let root = fixture_dir("missing-base");
    init_git(&root);
    fs::write(root.join("doc.md"), "Текст.\n").unwrap();
    git(&root, &["add", "doc.md"]);
    git(&root, &["commit", "-qm", "base"]);

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--changed-from",
            "definitely-missing-ref",
            "--allow-empty",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("failed --changed-from"), "stderr={stderr}");
    assert!(stderr.contains("fetch"), "stderr={stderr}");

    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn staged_selection_preserves_non_utf8_git_path_bytes() {
    use std::os::unix::ffi::OsStringExt;

    let root = fixture_dir("non-utf8");
    init_git(&root);
    let mut name = b"bad-".to_vec();
    name.push(0xff);
    name.extend_from_slice(b".md");
    let path = root.join(std::ffi::OsString::from_vec(name));
    fs::write(&path, "Я незнаю.\n").unwrap();
    let added = Command::new("git")
        .arg("add")
        .arg(&path)
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        added.status.success(),
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--staged",
            "--format",
            "jsonl",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let row: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        row["path_uri"].as_str().unwrap().contains("bad-%FF.md"),
        "row={row}"
    );
    assert!(!row["issues"].as_array().unwrap().is_empty());

    fs::remove_dir_all(root).unwrap();
}
