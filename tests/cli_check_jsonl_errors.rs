use std::io::Write as _;
use std::process::{Command, Output, Stdio};

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn run(input: &str) -> Output {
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
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn rows(output: &Output) -> Vec<serde_json::Value> {
    String::from_utf8(output.stdout.clone())
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn syntax_errors_and_request_schema_errors_have_distinct_codes() {
    let input = concat!(
        "not-json\n",
        "{\"version\":1,\"id\":\"missing-text\"}\n",
        "{\"version\":1,\"id\":9,\"text\":\"ok\",\"typo\":true}\n",
        "[1,2,3]\n",
    );
    let output = run(input);
    assert_eq!(output.status.code(), Some(1));
    let rows = rows(&output);
    assert_eq!(rows.len(), 4);

    assert_eq!(rows[0]["id"], serde_json::Value::Null);
    assert_eq!(rows[0]["error"]["code"], "invalid_json");

    assert_eq!(rows[1]["id"], "missing-text");
    assert_eq!(rows[1]["error"]["code"], "invalid_request");

    assert_eq!(rows[2]["id"], 9);
    assert_eq!(rows[2]["error"]["code"], "invalid_request");

    assert_eq!(rows[3]["id"], serde_json::Value::Null);
    assert_eq!(rows[3]["error"]["code"], "invalid_request");
}

#[test]
fn schema_error_does_not_stop_following_valid_request() {
    let input = concat!(
        "{\"version\":1,\"id\":\"bad\"}\n",
        "{\"version\":1,\"id\":\"good\",\"text\":\"Чистый текст.\"}\n",
    );
    let output = run(input);
    assert_eq!(output.status.code(), Some(1));
    let rows = rows(&output);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["id"], "bad");
    assert_eq!(rows[0]["error"]["code"], "invalid_request");
    assert_eq!(rows[1]["id"], "good");
    assert!(rows[1]["issues"].is_array());
}

#[test]
fn invalid_id_takes_precedence_over_unsupported_version_so_error_envelope_stays_schema_valid() {
    let output = run("{\"version\":2,\"id\":true,\"text\":\"Текст.\"}\n\
         {\"version\":2,\"id\":\"valid-id\",\"text\":\"Текст.\"}\n");
    assert!(!output.status.success());
    let rows = rows(&output);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["id"], serde_json::Value::Null);
    assert_eq!(rows[0]["error"]["code"], "invalid_request");
    assert_eq!(rows[1]["id"], "valid-id");
    assert_eq!(rows[1]["error"]["code"], "unsupported_version");
}
