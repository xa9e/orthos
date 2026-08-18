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
        "orthos-check-jsonl-requirements-{label}-{}-{nonce}",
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
fn check_jsonl_can_fail_closed_on_morphology_requirements_without_project_config() {
    let output = run_jsonl(
        "{\"version\":1,\"id\":\"demo\",\"text\":\"Текст.\"}\n",
        &["--no-config", "--require-production"],
    );
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("production morphology is unavailable"),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn check_jsonl_accepts_pinned_production_cache_requirements() {
    let root = scratch_path("requirements");
    std::fs::create_dir_all(&root).unwrap();
    let cache = root.join("production.bincache");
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
    std::fs::write(format!("{}.version", cache.display()), "test-release-v1\n").unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-jsonl",
            "--no-config",
            "--require-production",
            "--require-indexes",
            "--require-release",
            "test-release-v1",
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
        .write_all("{\"version\":1,\"id\":1,\"text\":\"Текст.\"}\n".as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = response_rows(&output);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["id"], 1);

    std::fs::remove_dir_all(root).unwrap();
}
