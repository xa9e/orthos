use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn changed_from_rejects_option_like_revision_before_invoking_git_diff() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-git-ref-validation-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    let init = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(init.status.success());

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--no-config",
            "--changed-from=--output=orthos-should-not-exist",
            "--allow-empty",
            "--quiet",
            "--format",
            "jsonl",
        ])
        .current_dir(&root)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("non-option Git revision"));
    assert!(!root.join("orthos-should-not-exist...HEAD").exists());

    fs::remove_dir_all(root).unwrap();
}
