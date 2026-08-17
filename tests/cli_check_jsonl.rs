use serde_json::Value;
use std::io::Write as _;
use std::process::{Command, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn scratch_path(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "orthos-check-jsonl-{label}-{}-{nonce}",
        std::process::id()
    ))
}

fn run_jsonl(input: &str, extra: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("check-jsonl")
        .args(extra)
        .arg("--morph-lexicon")
        .arg(demo_morph())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn check-jsonl");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .expect("write protocol input");
    child.wait_with_output().expect("wait for check-jsonl")
}

fn response_rows(output: &Output) -> Vec<Value> {
    String::from_utf8(output.stdout.clone())
        .expect("protocol output is UTF-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("protocol response JSON"))
        .collect()
}

#[test]
fn check_jsonl_preserves_multiline_documents_and_request_ids() {
    let input = concat!(
        r#"{"version":1,"id":"multi","text":"Я незнаю.\nслово , тест."}"#,
        "\n",
        r#"{"version":1,"id":2,"text":"Чистый текст."}"#,
        "\n",
    );
    let output = run_jsonl(input, &["--profile", "strict"]);
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = response_rows(&output);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["version"], 1);
    assert_eq!(rows[0]["id"], "multi");
    assert_eq!(rows[1]["id"], 2);
    let issues = rows[0]["issues"].as_array().unwrap();
    assert!(
        issues
            .iter()
            .any(|issue| { issue["rule_id"] == "ru.orthography.ne_common_confusables" })
    );
    assert!(issues.iter().any(|issue| {
        issue["rule_id"] == "ru.punctuation.no_space_before_mark" && issue["start"]["line"] == 2
    }));
    assert!(rows[1]["issues"].as_array().unwrap().is_empty());
}

#[test]
fn check_jsonl_emits_error_response_then_continues_and_fails_closed_at_eof() {
    let input = concat!(
        "not-json\n",
        r#"{"version":1,"id":"after-error","text":"Текст  с пробелом."}"#,
        "\n",
    );
    let output = run_jsonl(
        input,
        &[
            "--profile",
            "strict",
            "--rule-id",
            "ru.typography.multiple_spaces",
        ],
    );
    assert!(!output.status.success());
    let rows = response_rows(&output);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["error"]["code"], "invalid_json");
    assert_eq!(rows[1]["id"], "after-error");
    assert_eq!(rows[1]["issues"].as_array().unwrap().len(), 1);
    assert!(String::from_utf8_lossy(&output.stderr).contains("completed with 1 request error"));
}

#[test]
fn check_jsonl_rejects_version_id_and_request_size_protocol_violations() {
    let input = concat!(
        r#"{"version":2,"id":"future","text":"Текст."}"#,
        "\n",
        r#"{"version":1,"id":null,"text":"Текст."}"#,
        "\n",
        r#"{"version":1,"id":"too-big","text":"abcdefghijklmnop"}"#,
        "\n",
    );
    let output = run_jsonl(input, &["--max-request-bytes", "48"]);
    assert!(!output.status.success());
    let rows = response_rows(&output);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["id"], "future");
    assert_eq!(rows[0]["error"]["code"], "unsupported_version");
    assert_eq!(rows[1]["error"]["code"], "invalid_request");
    assert_eq!(rows[2]["error"]["code"], "request_too_large");
}

#[test]
fn check_jsonl_invalid_utf8_is_bounded_request_error_and_stream_continues() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-jsonl", "--morph-lexicon"])
        .arg(demo_morph())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let valid = r#"{"version":1,"id":"after-utf8","text":"Чистый текст."}"#.as_bytes();
    let mut input = vec![0xff, b'\n'];
    input.extend_from_slice(valid);
    input.push(b'\n');
    child.stdin.take().unwrap().write_all(&input).unwrap();
    let output = child.wait_with_output().unwrap();

    assert!(!output.status.success());
    let rows = response_rows(&output);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["error"]["code"], "invalid_utf8");
    assert_eq!(rows[1]["id"], "after-utf8");
    assert!(rows[1]["issues"].as_array().unwrap().is_empty());
}

#[test]
fn check_jsonl_indexed_binary_cache_matches_normal_check_for_model_rule() {
    let root = scratch_path("indexed");
    std::fs::create_dir_all(&root).unwrap();
    let cache = root.join("demo.bincache");
    let compile = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["compile-lexicon", "--input"])
        .arg(demo_morph())
        .arg("--output")
        .arg(&cache)
        .arg("--with-indexes")
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );

    let text = "Согласно важному приказа, встреча перенесена.";
    let ordinary_input = root.join("input.txt");
    std::fs::write(&ordinary_input, text).unwrap();
    let ordinary = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check",
            "--profile",
            "strict",
            "--format",
            "json",
            "--morph-lexicon",
        ])
        .arg(&cache)
        .arg(&ordinary_input)
        .output()
        .unwrap();
    assert!(ordinary.status.success());
    let expected: Vec<Value> = serde_json::from_slice(&ordinary.stdout).unwrap();

    let request = format!(
        "{}\n",
        serde_json::json!({"version": 1, "id": "indexed", "text": text})
    );
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-jsonl", "--profile", "strict", "--morph-lexicon"])
        .arg(&cache)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(request.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let rows = response_rows(&output);
    assert!(output.status.success());
    assert_eq!(rows[0]["issues"], serde_json::json!(expected));
    assert!(expected.iter().any(|issue| {
        issue["rule_id"] == "ru.grammar.preposition_nominal_group_government_basic"
    }));

    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_jsonl_binary_cache_requires_current_indexes_instead_of_full_load_fallback() {
    let root = scratch_path("missing-indexes");
    std::fs::create_dir_all(&root).unwrap();
    let cache = root.join("demo.bincache");
    let compile = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["compile-lexicon", "--input"])
        .arg(demo_morph())
        .arg("--output")
        .arg(&cache)
        .output()
        .unwrap();
    assert!(compile.status.success());
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-jsonl", "--morph-lexicon"])
        .arg(&cache)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("requires current RLI3/RLL1 indexes"),
        "stderr={stderr}"
    );
    assert!(stderr.contains("--with-indexes"), "stderr={stderr}");
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn check_jsonl_morph_cache_ceiling_resets_between_requests_and_bounds_one_request() {
    let root = scratch_path("morph-ceiling");
    std::fs::create_dir_all(&root).unwrap();
    let cache = root.join("demo.bincache");
    let compile = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["compile-lexicon", "--input"])
        .arg(demo_morph())
        .arg("--output")
        .arg(&cache)
        .arg("--with-indexes")
        .output()
        .unwrap();
    assert!(compile.status.success());
    let requests = [
        serde_json::json!({"version": 1, "id": 1, "text": "приказа"}),
        serde_json::json!({"version": 1, "id": 2, "text": "встреча"}),
        serde_json::json!({"version": 1, "id": 3, "text": "приказа встреча"}),
    ];
    let input = requests
        .iter()
        .map(|value| format!("{value}\n"))
        .collect::<String>();
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-jsonl",
            "--max-cached-morph-forms",
            "1",
            "--morph-lexicon",
        ])
        .arg(&cache)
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
    let output = child.wait_with_output().unwrap();
    let rows = response_rows(&output);
    assert!(!output.status.success());
    assert_eq!(rows.len(), 3);
    assert!(rows[0].get("issues").is_some());
    assert!(rows[1].get("issues").is_some());
    assert_eq!(rows[2]["error"]["code"], "check_failed");
    assert!(
        rows[2]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--max-cached-morph-forms is 1")
    );
    std::fs::remove_dir_all(root).unwrap();
}
