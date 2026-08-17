use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-config-filter-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn check(
    root: &std::path::Path,
    input: &std::path::Path,
    extra: &[&str],
) -> Vec<serde_json::Value> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
    command.args(["check", "--format", "json", "--morph-lexicon"]);
    command
        .arg(demo_morph())
        .args(extra)
        .arg(input)
        .current_dir(root);
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn cli_domain_filter_overrides_configured_domains() {
    let root = fixture_dir("domains");
    let input = root.join("input.txt");
    fs::write(&input, "Я незнаю.\n").unwrap();
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\ndomains: [grammar]\n",
    )
    .unwrap();

    assert!(check(&root, &input, &[]).is_empty());
    let orthography = check(&root, &input, &["--domain", "orthography"]);
    assert!(orthography.iter().any(|issue| {
        issue["rule_id"] == "ru.orthography.ne_common_confusables"
            || issue["rule_id"] == "ru.orthography.ne_with_common_verbs"
    }));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn configured_suppressions_are_applied_to_normal_checks() {
    let root = fixture_dir("suppression");
    let input = root.join("input.txt");
    fs::write(&input, "слово , слово\n").unwrap();
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\nsuppress_rules:\n  - ru.punctuation.no_space_before_mark\n",
    )
    .unwrap();

    let configured = check(&root, &input, &[]);
    assert!(
        configured
            .iter()
            .all(|issue| issue["rule_id"] != "ru.punctuation.no_space_before_mark")
    );

    let unconfigured = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check",
            "--no-config",
            "--format",
            "json",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .arg(&input)
        .current_dir(&root)
        .output()
        .unwrap();
    let issues: Vec<serde_json::Value> = serde_json::from_slice(&unconfigured.stdout).unwrap();
    assert!(
        issues
            .iter()
            .any(|issue| issue["rule_id"] == "ru.punctuation.no_space_before_mark")
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn invalid_configured_rule_id_reports_field_and_config_path() {
    let root = fixture_dir("invalid-rule-id");
    let input = root.join("input.txt");
    fs::write(&input, "Текст.\n").unwrap();
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\nexclude_rules: ['not a valid rule id']\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check", "--morph-lexicon"])
        .arg(demo_morph())
        .arg(&input)
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("exclude_rules"), "stderr={stderr}");
    assert!(stderr.contains(".orthos.yaml"), "stderr={stderr}");

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn configured_include_rules_select_a_small_project_policy_and_cli_rule_id_overrides_it() {
    let root = fixture_dir("include-rules");
    let input = root.join("input.txt");
    fs::write(&input, "слово слово ,\n").unwrap();
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\ninclude_rules:\n  - ru.punctuation.no_space_before_mark\n",
    )
    .unwrap();

    let configured = check(&root, &input, &[]);
    assert_eq!(configured.len(), 1, "issues={configured:?}");
    assert_eq!(
        configured[0]["rule_id"],
        "ru.punctuation.no_space_before_mark"
    );

    let overridden = check(&root, &input, &["--rule-id", "ru.grammar.repeated_word"]);
    assert_eq!(overridden.len(), 1, "issues={overridden:?}");
    assert_eq!(overridden[0]["rule_id"], "ru.grammar.repeated_word");

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn config_severities_apply_and_cli_severity_overrides_them() {
    let root = fixture_dir("severity");
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\nseverities: [warning]\n",
    )
    .unwrap();

    let from_config = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["plan", "--format", "json"])
        .current_dir(&root)
        .output()
        .unwrap();
    let explicit_warning = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "plan",
            "--no-config",
            "--severity",
            "warning",
            "--format",
            "json",
        ])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(from_config.status.success());
    assert!(explicit_warning.status.success());
    assert_eq!(from_config.stdout, explicit_warning.stdout);

    let overridden = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["plan", "--severity", "error", "--format", "json"])
        .current_dir(&root)
        .output()
        .unwrap();
    let explicit_error = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "plan",
            "--no-config",
            "--severity",
            "error",
            "--format",
            "json",
        ])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(overridden.status.success());
    assert_eq!(overridden.stdout, explicit_error.stdout);
    assert_ne!(from_config.stdout, overridden.stdout);

    fs::remove_dir_all(root).unwrap();
}
