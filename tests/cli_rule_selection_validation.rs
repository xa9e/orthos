use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture() -> (std::path::PathBuf, std::path::PathBuf) {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-rule-selection-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    let input = root.join("input.txt");
    fs::write(&input, "Я незнаю.\n").unwrap();
    (root, input)
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

#[test]
fn check_rejects_unknown_included_or_excluded_rule_ids() {
    let (root, input) = fixture();
    for flag in ["--rule-id", "--exclude-rule"] {
        let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args([
                "check",
                flag,
                "ru.definitely.not_a_real_rule",
                "--morph-lexicon",
            ])
            .arg(demo_morph())
            .arg(&input)
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(!output.status.success(), "flag={flag}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("unknown rule id"),
            "stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn valid_but_unknown_rule_id_in_project_config_fails_closed() {
    let (root, input) = fixture();
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\nexclude_rules:\n  - ru.definitely.not_a_real_rule\n",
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
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown rule id"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn planning_commands_reject_unknown_rule_ids() {
    let (root, _input) = fixture();
    for command_name in ["plan", "list-rules", "test-examples"] {
        let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args([command_name, "--rule-id", "ru.definitely.not_a_real_rule"])
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(!output.status.success(), "command={command_name}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("unknown rule id"),
            "command={command_name} stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_rejects_unknown_suppressed_rule_ids_from_cli_and_project_config() {
    let (root, input) = fixture();
    let unknown = "ru.validshape.but_missing";

    let cli = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check", "--suppress-rule", unknown, "--morph-lexicon"])
        .arg(demo_morph())
        .arg(&input)
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!cli.status.success());
    assert!(
        String::from_utf8_lossy(&cli.stderr).contains("unknown suppressed rule id"),
        "stderr={}",
        String::from_utf8_lossy(&cli.stderr)
    );

    fs::write(
        root.join(".orthos.yaml"),
        format!("version: 1\nsuppress_rules:\n  - {unknown}\n"),
    )
    .unwrap();
    let config = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check", "--morph-lexicon"])
        .arg(demo_morph())
        .arg(&input)
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!config.status.success());
    assert!(String::from_utf8_lossy(&config.stderr).contains("unknown suppressed rule id"));

    fs::remove_dir_all(root).unwrap();
}
