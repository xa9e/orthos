use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-git-selection-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn demo_morph() -> std::path::PathBuf {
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

fn init_git(root: &std::path::Path) {
    git(root, &["init", "-q"]);
    git(
        root,
        &["config", "user.email", "orthos-test@example.invalid"],
    );
    git(root, &["config", "user.name", "Orthos Test"]);
}

#[test]
fn staged_selection_filters_to_supported_document_paths() {
    let root = fixture_dir("staged");
    init_git(&root);
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("docs/guide.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("src/code.rs"), "fn main() {}\n").unwrap();
    git(&root, &["add", "."]);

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
    let rows = String::from_utf8(output.stdout).unwrap();
    assert_eq!(rows.lines().count(), 1, "rows={rows}");
    let row: serde_json::Value = serde_json::from_str(rows.lines().next().unwrap()).unwrap();
    assert_eq!(row["path_uri"], "docs/guide.md");

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn changed_from_selects_committed_pr_style_diff_from_nested_cwd() {
    let root = fixture_dir("changed-from");
    init_git(&root);
    fs::create_dir_all(root.join("docs/nested")).unwrap();
    fs::write(root.join("docs/guide.md"), "Чистый текст.\n").unwrap();
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "base"]);
    git(&root, &["tag", "orthos-base"]);

    fs::write(root.join("docs/guide.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("docs/new.txt"), "слово , тест.\n").unwrap();
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "change docs"]);

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--changed-from",
            "orthos-base",
            "--format",
            "jsonl",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(root.join("docs/nested"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = String::from_utf8(output.stdout).unwrap();
    let reports = rows
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(reports.len(), 2, "rows={rows}");
    assert_eq!(reports[0]["path_uri"], "docs/guide.md");
    assert_eq!(reports[1]["path_uri"], "docs/new.txt");

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn git_selection_empty_and_invalid_modes_are_fail_closed() {
    let root = fixture_dir("fail-closed");
    init_git(&root);

    let empty = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree", "--staged", "--morph-lexicon"])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!empty.status.success());
    assert!(String::from_utf8_lossy(&empty.stderr).contains("matched no files"));

    let allowed = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree", "--staged", "--allow-empty", "--morph-lexicon"])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(allowed.status.success());

    let invalid_ref = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--changed-from",
            "--definitely-an-option",
            "--allow-empty",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!invalid_ref.status.success());

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn git_selection_rejects_mixed_manual_inputs_and_non_git_directories() {
    let root = fixture_dir("mixed");
    init_git(&root);
    fs::write(root.join("doc.md"), "Текст.\n").unwrap();
    git(&root, &["add", "doc.md"]);

    let mixed = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree", "doc.md", "--staged", "--morph-lexicon"])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!mixed.status.success());
    let mixed_stderr = String::from_utf8_lossy(&mixed.stderr);
    assert!(
        mixed_stderr.contains("cannot be used with") || mixed_stderr.contains("cannot be combined"),
        "stderr={mixed_stderr}"
    );

    let outside = fixture_dir("outside");
    let not_git = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree", "--staged", "--allow-empty", "--morph-lexicon"])
        .arg(demo_morph())
        .current_dir(&outside)
        .output()
        .unwrap();
    assert!(!not_git.status.success());
    assert!(String::from_utf8_lossy(&not_git.stderr).contains("Git worktree"));

    fs::remove_dir_all(root).unwrap();
    fs::remove_dir_all(outside).unwrap();
}

#[test]
fn tracked_selection_ignores_untracked_documents() {
    let root = fixture_dir("tracked");
    init_git(&root);
    fs::write(root.join("tracked.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("ignored-untracked.md"), "слово , тест.\n").unwrap();
    git(&root, &["add", "tracked.md"]);
    git(&root, &["commit", "-qm", "tracked doc"]);

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--tracked",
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
    let rows = String::from_utf8(output.stdout).unwrap();
    assert_eq!(rows.lines().count(), 1, "rows={rows}");
    assert!(rows.contains("tracked.md"));
    assert!(!rows.contains("ignored-untracked.md"));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn tracked_selection_does_not_recurse_into_gitlink_working_tree() {
    let root = fixture_dir("gitlink");
    init_git(&root);
    fs::write(root.join("base.md"), "Чистый текст.\n").unwrap();
    git(&root, &["add", "base.md"]);
    git(&root, &["commit", "-qm", "base"]);
    let head = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(head.status.success());
    let head = String::from_utf8(head.stdout).unwrap();
    let head = head.trim();

    fs::create_dir_all(root.join("vendor/submodule")).unwrap();
    fs::write(root.join("vendor/submodule/README.md"), "Я незнаю.\n").unwrap();
    let cacheinfo = format!("160000,{head},vendor/submodule");
    git(&root, &["update-index", "--add", "--cacheinfo", &cacheinfo]);

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--tracked",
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
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("base.md"), "stdout={stdout}");
    assert!(!stdout.contains("submodule/README.md"), "stdout={stdout}");

    fs::remove_dir_all(root).unwrap();
}
