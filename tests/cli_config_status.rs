use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-config-status-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn config_status_reports_discovered_project_config_as_json() {
    let root = fixture_dir("loaded");
    let nested = root.join("nested");
    fs::create_dir_all(&nested).unwrap();
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\nprofile: strict\nfail_on: warning\nseverities: [warning, error]\nmorphology:\n  require_production: true\n  require_indexes: true\n  release: morph-cache-v2\ntree:\n  extensions: [.MD, rst]\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["config-status", "--format", "json"])
        .current_dir(&nested)
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["loaded"], true);
    assert_eq!(report["config"]["profile"], "strict");
    assert_eq!(report["config"]["fail_on"], "warning");
    assert_eq!(report["config"]["tree"]["extensions"][0], ".MD");
    assert_eq!(report["config"]["tree"]["extensions"][1], "rst");
    assert_eq!(report["effective"]["profile"], "strict");
    assert_eq!(
        report["effective"]["severities"],
        serde_json::json!(["warning", "error"])
    );
    assert_eq!(report["effective"]["fail_on"], "warning");
    assert_eq!(report["effective"]["morphology_require_production"], true);
    assert_eq!(report["effective"]["morphology_require_indexes"], true);
    assert_eq!(report["effective"]["morphology_release"], "morph-cache-v2");
    assert_eq!(
        report["effective"]["tree_extensions"],
        serde_json::json!(["md", "rst"])
    );
    assert!(
        report["effective"]["tree_exclude_dirs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value == "target")
    );
    assert!(report["effective"]["tree_jobs"].as_u64().unwrap() >= 1);
    assert!(report["path"].as_str().unwrap().ends_with(".orthos.yaml"));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn config_status_no_config_shows_builtin_defaults() {
    let root = fixture_dir("none");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["config-status", "--no-config", "--format", "json"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["loaded"], false);
    assert!(report["path"].is_null());
    assert_eq!(report["defaults"]["profile"], "default");
    assert_eq!(report["effective"]["profile"], "default");
    assert_eq!(
        report["effective"]["tree_extensions"],
        serde_json::json!(["md", "txt"])
    );
    assert!(report["effective"]["tree_jobs"].as_u64().unwrap() >= 1);
    assert_eq!(report["defaults"]["tree_jobs"], "auto (max 8)");
    assert_eq!(
        report["defaults"]["tree_extensions"],
        serde_json::json!(["md", "txt"])
    );
    assert!(
        report["defaults"]["tree_exclude_dirs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value == ".pytest_cache")
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn config_status_reports_explicit_config_source() {
    let root = fixture_dir("explicit-source");
    let config = root.join("custom.yaml");
    fs::write(&config, "version: 1\nprofile: strict\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["config-status", "--config"])
        .arg(&config)
        .arg("--format")
        .arg("json")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["loaded"], true);
    assert_eq!(report["explicit"], true);

    fs::remove_dir_all(root).unwrap();
}
