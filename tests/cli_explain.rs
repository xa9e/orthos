use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-explain-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn explain_json_returns_rule_metadata_and_examples() {
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "explain",
            "ru.punctuation.no_space_before_mark",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["rule"]["id"], "ru.punctuation.no_space_before_mark");
    assert_eq!(value["rule"]["domain"], "punctuation");
    assert!(value["detector_kind"].is_string());
    assert!(value["default_safe"].is_boolean());
    assert!(!value["rule"]["examples"].as_array().unwrap().is_empty());
}

#[test]
fn explain_rejects_unknown_and_malformed_rule_ids() {
    for rule_id in ["ru.validshape.but_missing", "not a rule id"] {
        let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args(["explain", rule_id])
            .output()
            .unwrap();
        assert!(!output.status.success(), "rule_id={rule_id}");
        assert!(!output.stderr.is_empty());
    }
}

#[test]
fn explain_works_from_a_detached_binary_with_embedded_rules() {
    let root = fixture_dir("detached");
    let copied = root.join("orthos-copy");
    fs::copy(env!("CARGO_BIN_EXE_orthos"), &copied).unwrap();

    let output = Command::new(&copied)
        .args(["explain", "ru.punctuation.no_space_before_mark"])
        .current_dir(&root)
        .env_remove("ORTHOS_HOME")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("ru.punctuation.no_space_before_mark"));
    assert!(stdout.contains("Examples:"));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn explain_suggests_close_rule_id_for_a_typo() {
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["explain", "ru.punctuation.no_space_before_makr"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("ru.punctuation.no_space_before_mark"),
        "stderr={stderr}"
    );
}
