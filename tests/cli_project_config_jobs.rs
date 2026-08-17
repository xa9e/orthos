use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-config-jobs-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn config_status_reports_tree_jobs_and_zero_is_rejected() {
    let root = fixture_dir("jobs");
    fs::write(root.join(".orthos.yaml"), "version: 1\ntree:\n  jobs: 3\n").unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["config-status", "--format", "json"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(status.status.success());
    let report: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(report["config"]["tree"]["jobs"], 3);

    fs::write(root.join(".orthos.yaml"), "version: 1\ntree:\n  jobs: 0\n").unwrap();
    let rejected = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("config-status")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("tree.jobs"));

    fs::remove_dir_all(root).unwrap();
}
