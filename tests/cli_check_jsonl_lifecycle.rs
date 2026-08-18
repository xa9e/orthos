use std::io::{BufRead as _, BufReader, Write as _};
use std::process::{Command, Stdio};

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

#[test]
fn check_jsonl_flushes_each_response_before_stdin_eof() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-jsonl",
            "--no-config",
            "--profile",
            "strict",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut stdout = BufReader::new(stdout);

    stdin
        .write_all(b"{\"version\":1,\"id\":1,\"text\":\"clean text\"}\n")
        .unwrap();
    stdin.flush().unwrap();
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    let first: serde_json::Value = serde_json::from_str(&first).unwrap();
    assert_eq!(first["id"], 1);

    // The process must still accept another request: receiving the first
    // response did not depend on EOF/child shutdown.
    stdin
        .write_all("{\"version\":1,\"id\":2,\"text\":\"Я незнаю.\"}\n".as_bytes())
        .unwrap();
    stdin.flush().unwrap();
    let mut second = String::new();
    stdout.read_line(&mut second).unwrap();
    let second: serde_json::Value = serde_json::from_str(&second).unwrap();
    assert_eq!(second["id"], 2);
    assert!(!second["issues"].as_array().unwrap().is_empty());

    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success());
}

#[test]
fn check_jsonl_fail_on_does_not_delay_responses_until_gate_exit() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-jsonl",
            "--no-config",
            "--profile",
            "strict",
            "--rule-id",
            "ru.typography.multiple_spaces",
            "--fail-on",
            "warning",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut stdout = BufReader::new(stdout);

    stdin
        .write_all("{\"version\":1,\"id\":\"gate\",\"text\":\"Текст  с пробелом.\"}\n".as_bytes())
        .unwrap();
    stdin.flush().unwrap();
    let mut row = String::new();
    stdout.read_line(&mut row).unwrap();
    let row: serde_json::Value = serde_json::from_str(&row).unwrap();
    assert_eq!(row["id"], "gate");
    assert_eq!(row["issues"].as_array().unwrap().len(), 1);

    drop(stdin);
    assert_eq!(child.wait().unwrap().code(), Some(2));
}

#[test]
fn check_jsonl_accepts_crlf_framing_and_empty_input() {
    let empty = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-jsonl", "--no-config", "--morph-lexicon"])
        .arg(demo_morph())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(empty.status.success());
    assert!(empty.stdout.is_empty());

    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-jsonl", "--no-config", "--morph-lexicon"])
        .arg(demo_morph())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"{\"version\":1,\"id\":7,\"text\":\"clean\"}\r\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let response: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(response["id"], 7);
}

#[test]
fn check_jsonl_crlf_framing_does_not_consume_request_byte_budget() {
    use std::io::Write as _;
    use std::process::Stdio;

    let line = b"{\"version\":1,\"id\":8,\"text\":\"clean\"}";
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-jsonl",
            "--no-config",
            "--max-request-bytes",
            &line.len().to_string(),
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(line).unwrap();
    stdin.write_all(b"\r\n").unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let row: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(row["id"], 8);
}

#[test]
fn check_jsonl_emits_final_response_without_terminal_newline() {
    use std::io::Write as _;
    use std::process::Stdio;

    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-jsonl", "--no-config", "--morph-lexicon"])
        .arg(demo_morph())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"{\"version\":1,\"id\":\"last\",\"text\":\"clean\"}")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let row: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(row["id"], "last");
}
