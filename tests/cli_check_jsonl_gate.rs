use std::fs;
use std::io::Write as _;
use std::process::{Command, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-check-jsonl-gate-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn run(root: Option<&std::path::Path>, args: &[&str], input: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
    command
        .arg("check-jsonl")
        .args(args)
        .arg("--morph-lexicon")
        .arg(demo_morph())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(root) = root {
        command.current_dir(root);
    }
    let mut child = command.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

const WARNING_REQUEST: &str =
    "{\"version\":1,\"id\":\"warning\",\"text\":\"Текст  с пробелом.\"}\n";

#[test]
fn check_jsonl_fail_on_turns_finite_stream_into_ci_gate_after_emitting_response() {
    let output = run(
        None,
        &[
            "--no-config",
            "--profile",
            "strict",
            "--rule-id",
            "ru.typography.multiple_spaces",
            "--fail-on",
            "warning",
        ],
        WARNING_REQUEST,
    );
    assert_eq!(output.status.code(), Some(2));
    let response: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(response["id"], "warning");
    assert_eq!(response["issues"].as_array().unwrap().len(), 1);
}

#[test]
fn check_jsonl_fail_on_respects_severity_threshold() {
    let output = run(
        None,
        &[
            "--no-config",
            "--profile",
            "strict",
            "--rule-id",
            "ru.typography.multiple_spaces",
            "--fail-on",
            "error",
        ],
        WARNING_REQUEST,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!output.stdout.is_empty());
}

#[test]
fn check_jsonl_request_errors_take_exit_code_precedence_over_findings_gate() {
    let input = format!("not-json\n{WARNING_REQUEST}");
    let output = run(
        None,
        &[
            "--no-config",
            "--profile",
            "strict",
            "--rule-id",
            "ru.typography.multiple_spaces",
            "--fail-on",
            "warning",
        ],
        &input,
    );
    assert_eq!(output.status.code(), Some(1));
    let rows = String::from_utf8(output.stdout).unwrap();
    assert_eq!(rows.lines().count(), 2);
    assert!(rows.contains("invalid_json"));
    assert!(rows.contains("multiple_spaces"));
}

#[test]
fn project_fail_on_applies_to_stream_and_cli_flag_overrides_it() {
    let root = fixture_dir("project-policy");
    fs::write(root.join(".orthos.yaml"), "version: 1\nfail_on: warning\n").unwrap();

    let from_config = run(
        Some(&root),
        &[
            "--profile",
            "strict",
            "--rule-id",
            "ru.typography.multiple_spaces",
        ],
        WARNING_REQUEST,
    );
    assert_eq!(from_config.status.code(), Some(2));

    let overridden = run(
        Some(&root),
        &[
            "--profile",
            "strict",
            "--rule-id",
            "ru.typography.multiple_spaces",
            "--fail-on",
            "error",
        ],
        WARNING_REQUEST,
    );
    assert!(
        overridden.status.success(),
        "{}",
        String::from_utf8_lossy(&overridden.stderr)
    );

    fs::remove_dir_all(root).unwrap();
}
