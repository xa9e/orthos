use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_path(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "orthos-morph-status-{label}-{}-{nonce}.tsv",
        std::process::id()
    ))
}

#[test]
fn morph_status_reports_explicit_lexicon_without_loading_it() {
    let path = fixture_path("explicit");
    fs::write(&path, "not even parsed by status\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["morph-status", "--format", "json", "--morph-lexicon"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["backend"], "explicit-lexicon");
    assert_eq!(report["production_ready"], true);
    assert_eq!(report["exists"], true);
    fs::remove_file(path).unwrap();
}

#[test]
fn morph_status_require_production_rejects_missing_explicit_source() {
    let path = fixture_path("missing");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["morph-status", "--format", "json", "--morph-lexicon"])
        .arg(&path)
        .arg("--require-production")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["backend"], "missing-explicit-source");
    assert_eq!(report["production_ready"], false);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("production morphology is unavailable")
    );
}
