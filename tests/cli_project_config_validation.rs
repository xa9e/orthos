use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-project-config-validation-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn write_config(root: &std::path::Path, body: &str) {
    fs::write(root.join(".orthos.yaml"), body).unwrap();
}

#[test]
fn unsupported_config_version_is_rejected() {
    let root = fixture_dir("version");
    let input = root.join("input.txt");
    fs::write(&input, "Текст.\n").unwrap();
    write_config(&root, "version: 99\n");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check", "--morph-lexicon"])
        .arg(demo_morph())
        .arg(&input)
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("unsupported project config version 99")
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn automatic_config_discovery_does_not_cross_git_root() {
    let parent = fixture_dir("git-boundary-parent");
    let repo = parent.join("repo");
    let nested = repo.join("docs/nested");
    fs::create_dir_all(&nested).unwrap();
    fs::create_dir_all(repo.join(".git")).unwrap();
    fs::write(parent.join(".orthos.yaml"), "version: 1\nprofile: strict\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["config-status", "--format", "json"])
        .current_dir(&nested)
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["loaded"], false);
    assert!(report["path"].is_null());

    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn config_status_rejects_invalid_enum_and_tree_values_before_any_check_runs() {
    let root = fixture_dir("invalid-values");
    for config in [
        "version: 1\nprofile: definitely-not-a-profile\n",
        "version: 1\nfail_on: catastrophic\n",
        "version: 1\ndomains: [not-a-domain]\n",
        "version: 1\ntree:\n  extensions: ['']\n",
        "version: 1\ntree:\n  exclude_dirs: ['generated/cache']\n",
        "version: 1\nmorphology:\n  require_indexes: true\n  require_production: false\n",
    ] {
        fs::write(root.join(".orthos.yaml"), config).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args(["config-status", "--format", "json"])
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(!output.status.success(), "config={config:?}");
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn morphology_release_requires_production_and_safe_tag() {
    let root = fixture_dir("morph-release-validation");
    let input = root.join("input.txt");
    fs::write(&input, "Текст.\n").unwrap();

    for body in [
        "version: 1\nmorphology:\n  release: morph-cache-v2\n",
        "version: 1\nmorphology:\n  require_production: true\n  release: ../../escape\n",
    ] {
        write_config(&root, body);
        let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args(["check", "--morph-lexicon"])
            .arg(demo_morph())
            .arg(&input)
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(!output.status.success(), "body={body}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("morphology"),
            "stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn unknown_project_config_severity_is_rejected() {
    let root = fixture_dir("bad-severity");
    let input = root.join("input.txt");
    fs::write(&input, "Текст.\n").unwrap();
    write_config(&root, "version: 1\nseverities: [critical]\n");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check", "--morph-lexicon"])
        .arg(demo_morph())
        .arg(&input)
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("invalid severity `critical`"),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn unknown_nested_project_config_fields_are_rejected() {
    let root = fixture_dir("unknown-nested");
    let input = root.join("input.txt");
    fs::write(&input, "Текст.\n").unwrap();

    for body in [
        "version: 1\ntree:\n  extensionz: [md]\n",
        "version: 1\nmorphology:\n  require_producton: true\n",
    ] {
        write_config(&root, body);
        let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args(["check", "--morph-lexicon"])
            .arg(demo_morph())
            .arg(&input)
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(!output.status.success(), "body={body}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("unknown field"),
            "stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fs::remove_dir_all(root).unwrap();
}
