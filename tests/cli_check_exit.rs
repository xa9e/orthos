use serde_json::Value;
use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture(text: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-check-exit-{}-{nonce}.txt",
        std::process::id()
    ));
    fs::write(&path, text).expect("fixture writes");
    path
}

fn check(path: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
    command
        .arg("check")
        .arg(path)
        .arg("--rules")
        .arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("rules"))
        .arg("--profile")
        .arg("strict")
        .arg("--format")
        .arg("json");
    command
}

#[test]
fn check_remains_successful_with_diagnostics_without_fail_on() {
    let path = fixture("Текст  с лишним пробелом.\n");
    let output = check(&path).output().expect("check executes");
    fs::remove_file(path).unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let payload: Vec<Value> = serde_json::from_slice(&output.stdout).expect("JSON diagnostics");
    assert!(!payload.is_empty());
}

#[test]
fn fail_on_warning_returns_two_and_preserves_json_output() {
    let path = fixture("Текст  с лишним пробелом.\n");
    let output = check(&path)
        .arg("--fail-on")
        .arg("warning")
        .output()
        .expect("check executes");
    fs::remove_file(path).unwrap();
    assert_eq!(
        output.status.code(),
        Some(2),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let payload: Vec<Value> = serde_json::from_slice(&output.stdout).expect("JSON diagnostics");
    assert!(payload.iter().any(|issue| issue["severity"] == "warning"));
}

#[test]
fn fail_on_error_ignores_warnings_but_fails_on_errors() {
    let warning_path = fixture("Текст  с лишним пробелом.\n");
    let warning = check(&warning_path)
        .arg("--fail-on")
        .arg("error")
        .output()
        .expect("check executes");
    fs::remove_file(warning_path).unwrap();
    assert!(
        warning.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&warning.stderr)
    );

    let error_path = fixture("мaма пришла.\n");
    let error = check(&error_path)
        .arg("--fail-on")
        .arg("error")
        .output()
        .expect("check executes");
    fs::remove_file(error_path).unwrap();
    assert_eq!(
        error.status.code(),
        Some(2),
        "stderr: {}",
        String::from_utf8_lossy(&error.stderr)
    );
    let payload: Vec<Value> = serde_json::from_slice(&error.stdout).expect("JSON diagnostics");
    assert!(payload.iter().any(|issue| issue["severity"] == "error"));
}

#[test]
fn fail_on_warning_keeps_clean_document_successful() {
    let path = fixture("Сервис работает стабильно.\n");
    let output = check(&path)
        .arg("--fail-on")
        .arg("warning")
        .output()
        .expect("check executes");
    fs::remove_file(path).unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let payload: Vec<Value> = serde_json::from_slice(&output.stdout).expect("JSON diagnostics");
    assert!(payload.is_empty(), "unexpected diagnostics: {payload:?}");
}
