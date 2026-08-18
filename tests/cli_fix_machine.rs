use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-cli-fix-machine-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir(&path).expect("fixture directory creates");
    path
}

fn fix_command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
    command
        .arg("fix")
        .arg("--rules")
        .arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("rules"))
        .arg("--profile")
        .arg("strict")
        .arg("--rule-id")
        .arg("ru.typography.multiple_spaces");
    command
}

#[test]
fn fix_json_from_stdin_is_quiet_replayable_and_keeps_text_mode_default() {
    use std::io::Write as _;
    use std::process::Stdio;

    let original = "Текст  с пробелом и слово , тест.\n";
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "fix",
            "--no-config",
            "--profile",
            "strict",
            "--format",
            "json",
            "--quiet",
            "--morph-lexicon",
        ])
        .arg(&morph)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(original.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["changed"], true);
    assert_eq!(value["text"], "Текст с пробелом и слово, тест.\n");
    assert_eq!(value["applied_fixes"], 2);
    assert_eq!(value["source_sha256"].as_str().unwrap().len(), 64);
    assert_eq!(value["result_sha256"].as_str().unwrap().len(), 64);
    assert_ne!(value["source_sha256"], value["result_sha256"]);
    assert_eq!(
        value["stages"].as_u64().unwrap() as usize,
        value["stage_fixes"].as_array().unwrap().len()
    );
}

#[test]
fn fix_json_rejects_file_write_modes() {
    let root = fixture_dir("json-write-conflict");
    fs::create_dir_all(&root).unwrap();
    let input = root.join("input.txt");
    fs::write(&input, "Текст  с пробелом.\n").unwrap();
    for args in [
        vec!["--in-place".to_owned()],
        vec![
            "--output".to_owned(),
            root.join("out.txt").display().to_string(),
        ],
    ] {
        let output = fix_command()
            .arg(&input)
            .args(["--format", "json"])
            .args(&args)
            .output()
            .unwrap();
        assert!(!output.status.success(), "args={args:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("in-memory machine result"),
            "stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn fix_json_fail_on_changes_emits_payload_before_status_two() {
    use std::io::Write as _;
    use std::process::Stdio;

    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "fix",
            "--no-config",
            "--profile",
            "strict",
            "--format",
            "json",
            "--quiet",
            "--fail-on-changes",
            "--morph-lexicon",
        ])
        .arg(&morph)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all("Текст  с пробелом.\n".as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stderr.is_empty());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["changed"], true);
    assert_eq!(value["text"], "Текст с пробелом.\n");
}
