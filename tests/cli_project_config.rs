use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-config-{label}-{}-{nonce}",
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

fn parse_issues(output: &[u8]) -> Vec<serde_json::Value> {
    serde_json::from_slice(output).expect("JSON issues")
}

#[test]
fn discovered_config_applies_rule_exclusions_and_no_config_bypasses_it() {
    let root = fixture_dir("discovery");
    let nested = root.join("nested/deeper");
    fs::create_dir_all(&nested).unwrap();
    let input = root.join("input.txt");
    fs::write(&input, "Я незнаю.\n").unwrap();
    write_config(
        &root,
        "version: 1\nexclude_rules:\n  - ru.orthography.ne_common_confusables\n  - ru.orthography.ne_with_common_verbs\n",
    );

    let configured = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check", "--format", "json", "--morph-lexicon"])
        .arg(demo_morph())
        .arg(&input)
        .current_dir(&nested)
        .output()
        .unwrap();
    assert!(configured.status.success());
    assert!(parse_issues(&configured.stdout).is_empty());

    let bypassed = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check",
            "--no-config",
            "--format",
            "json",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .arg(&input)
        .current_dir(&nested)
        .output()
        .unwrap();
    assert!(bypassed.status.success());
    assert!(
        parse_issues(&bypassed.stdout)
            .iter()
            .any(|issue| issue["rule_id"] == "ru.orthography.ne_common_confusables")
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn config_fail_on_provides_a_project_wide_ci_default() {
    let root = fixture_dir("fail-on");
    let input = root.join("input.txt");
    fs::write(&input, "Я незнаю.\n").unwrap();
    write_config(&root, "version: 1\nfail_on: warning\n");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check", "--format", "json", "--morph-lexicon"])
        .arg(demo_morph())
        .arg(&input)
        .current_dir(&root)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(!parse_issues(&output.stdout).is_empty());

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn explicit_cli_profile_overrides_project_profile() {
    let root = fixture_dir("profile");
    let input = root.join("input.txt");
    fs::write(&input, "Я незнаю.\n").unwrap();
    write_config(&root, "version: 1\nprofile: grammar-research\n");

    let configured = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check", "--format", "json", "--morph-lexicon"])
        .arg(demo_morph())
        .arg(&input)
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(parse_issues(&configured.stdout).is_empty());

    let overridden = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check",
            "--profile",
            "strict",
            "--format",
            "json",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .arg(&input)
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        parse_issues(&overridden.stdout)
            .iter()
            .any(|issue| issue["rule_id"] == "ru.orthography.ne_common_confusables")
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn tree_config_controls_extensions_and_adds_excluded_directories() {
    let root = fixture_dir("tree");
    let docs = root.join("docs");
    fs::create_dir_all(docs.join("generated")).unwrap();
    fs::write(docs.join("visible.rst"), "Я незнаю.\n").unwrap();
    fs::write(docs.join("ignored.md"), "Я незнаю.\n").unwrap();
    fs::write(docs.join("generated/hidden.rst"), "Я незнаю.\n").unwrap();
    write_config(
        &root,
        "version: 1\ntree:\n  extensions: [rst]\n  exclude_dirs: [generated]\n",
    );

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree"])
        .arg(&docs)
        .args(["--format", "jsonl", "--morph-lexicon"])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(output.status.success());
    let rows = String::from_utf8(output.stdout).unwrap();
    let reports = rows.lines().collect::<Vec<_>>();
    assert_eq!(reports.len(), 1);
    assert!(reports[0].contains("visible.rst"));
    assert!(!reports[0].contains("generated"));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn invalid_config_field_fails_closed_with_config_path() {
    let root = fixture_dir("invalid");
    let input = root.join("input.txt");
    fs::write(&input, "Текст.\n").unwrap();
    write_config(&root, "version: 1\nprofiel: strict\n");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check", "--morph-lexicon"])
        .arg(demo_morph())
        .arg(&input)
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(".orthos.yaml"), "stderr={stderr}");
    assert!(stderr.contains("unknown field"), "stderr={stderr}");

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn explicit_config_path_works_outside_its_directory() {
    let root = fixture_dir("explicit");
    let elsewhere = fixture_dir("elsewhere");
    let input = root.join("input.txt");
    fs::write(&input, "Я незнаю.\n").unwrap();
    let config = root.join("custom.yaml");
    fs::write(&config, "version: 1\nprofile: grammar-research\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check", "--config"])
        .arg(&config)
        .args(["--format", "json", "--morph-lexicon"])
        .arg(demo_morph())
        .arg(&input)
        .current_dir(&elsewhere)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(parse_issues(&output.stdout).is_empty());

    fs::remove_dir_all(root).unwrap();
    fs::remove_dir_all(elsewhere).unwrap();
}

#[test]
fn explicit_missing_config_is_an_error_but_automatic_absence_is_not() {
    let root = fixture_dir("missing");
    let input = root.join("input.txt");
    fs::write(&input, "Текст.\n").unwrap();

    let automatic = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check", "--format", "json", "--morph-lexicon"])
        .arg(demo_morph())
        .arg(&input)
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(automatic.status.success());

    let missing = root.join("missing.yaml");
    let explicit = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check", "--config"])
        .arg(&missing)
        .arg("--morph-lexicon")
        .arg(demo_morph())
        .arg(&input)
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!explicit.status.success());
    assert!(String::from_utf8_lossy(&explicit.stderr).contains("failed to read project config"));

    fs::remove_dir_all(root).unwrap();
}
