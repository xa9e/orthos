use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-doctor-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn embedded_rule_count() -> usize {
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["--no-config", "list-rules", "--all", "--format", "json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice::<serde_json::Value>(&output.stdout)
        .unwrap()
        .as_array()
        .unwrap()
        .len()
}

#[test]
fn doctor_json_reports_config_rules_and_demo_morphology() {
    let root = fixture_dir("json");
    fs::write(root.join(".orthos.yaml"), "version: 1\nprofile: strict\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["doctor", "--format", "json", "--morph-lexicon"])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["rules"]["rules"], embedded_rule_count());
    assert_eq!(report["rules"]["sources"], 16);
    assert!(
        report["config"]["path"]
            .as_str()
            .unwrap()
            .ends_with(".orthos.yaml")
    );
    assert_eq!(report["config"]["profile"], "strict");
    assert_eq!(report["config"]["require_production_morphology"], false);
    assert_eq!(report["config"]["require_morphology_indexes"], false);
    assert_eq!(report["morphology"]["backend"], "demo-explicit");
    assert_eq!(report["requirements"]["require_production"], false);
    assert_eq!(report["requirements"]["require_indexes"], false);
    assert_eq!(report["requirements"]["satisfied"], true);
    assert_eq!(report["morph_installer"]["backend"], "native-rust");
    assert_eq!(report["morph_installer"]["external_tools_required"], false);
    assert_eq!(report["morphology"]["production_ready"], false);
    assert!(report["morphology"]["discovery"].is_string());
    assert!(
        report["morphology"]["recommendation"]
            .as_str()
            .unwrap()
            .contains("morph-install")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn doctor_require_production_fails_after_printing_actionable_report() {
    let root = fixture_dir("require");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "doctor",
            "--format",
            "json",
            "--require-production",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["morphology"]["production_ready"], false);
    assert_eq!(report["requirements"]["require_production"], true);
    assert_eq!(report["requirements"]["satisfied"], false);
    assert!(String::from_utf8_lossy(&output.stderr).contains("morph-install"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn doctor_with_no_config_still_reports_embedded_or_checkout_rules() {
    let root = fixture_dir("none");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "doctor",
            "--no-config",
            "--format",
            "json",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["config"]["path"].is_null());
    assert_eq!(report["config"]["profile"], "default");
    assert_eq!(report["rules"]["rules"], embedded_rule_count());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn doctor_rejects_unknown_configured_suppression_against_selected_corpus() {
    let root = fixture_dir("unknown-suppression");
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\nsuppress_rules:\n  - ru.validshape.but_missing\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["doctor", "--morph-lexicon"])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unknown rule id"), "stderr={stderr}");
    assert!(stderr.contains("suppress_rules"), "stderr={stderr}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn doctor_enforces_morphology_requirements_from_project_config() {
    let root = fixture_dir("config-morph-policy");
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\nmorphology:\n  require_production: true\n  require_indexes: true\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["doctor", "--format", "json", "--morph-lexicon"])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["config"]["require_production_morphology"], true);
    assert_eq!(report["config"]["require_morphology_indexes"], true);
    assert_eq!(report["morphology"]["production_ready"], false);
    assert!(String::from_utf8_lossy(&output.stderr).contains("morph-install"));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn doctor_human_output_points_unconfigured_projects_to_init() {
    let root = fixture_dir("human-init-hint");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["doctor", "--morph-lexicon"])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("orthos init"), "stdout={stdout}");
    assert!(stdout.contains("orthos morph-install"), "stdout={stdout}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn doctor_cli_can_require_exact_release_marker() {
    let root = fixture_dir("doctor-release-pin");
    let cache = root.join("tiny.bincache");
    fs::write(&cache, b"RLM2-test-cache").unwrap();
    fs::write(format!("{}.version", cache.display()), "morph-cache-v2\n").unwrap();

    let matching = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["doctor", "--morph-lexicon"])
        .arg(&cache)
        .args(["--require-release", "morph-cache-v2"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(matching.status.success());

    let mismatch = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["doctor", "--morph-lexicon"])
        .arg(&cache)
        .args(["--require-release", "other-release"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!mismatch.status.success());
    assert!(String::from_utf8_lossy(&mismatch.stderr).contains("release mismatch"));

    fs::remove_dir_all(root).unwrap();
}
