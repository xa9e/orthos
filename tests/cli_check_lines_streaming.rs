use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-check-lines-streaming-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

#[test]
fn check_lines_flushes_each_response_before_input_eof() {
    use std::io::{BufRead as _, BufReader, Write as _};
    use std::process::Stdio;

    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-lines",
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
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    stdin.write_all("Я незнаю.\n".as_bytes()).unwrap();
    stdin.flush().unwrap();
    let mut first = String::new();
    stdout.read_line(&mut first).unwrap();
    let first: serde_json::Value = serde_json::from_str(&first).unwrap();
    assert!(first.as_array().is_some_and(|issues| !issues.is_empty()));

    stdin.write_all("Чистый текст.\n".as_bytes()).unwrap();
    stdin.flush().unwrap();
    let mut second = String::new();
    stdout.read_line(&mut second).unwrap();
    let second: serde_json::Value = serde_json::from_str(&second).unwrap();
    assert!(second.is_array());

    drop(stdin);
    drop(stdout);
    let status = child.wait().unwrap();
    assert!(status.success());
}

#[test]
fn check_lines_bounds_physical_line_bytes_and_preserves_prior_rows() {
    let root = fixture_dir("bounded-lines");
    let input = root.join("input.bin");
    fs::write(&input, b"test\nthis-line-is-definitely-too-long\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-lines",
            "--no-config",
            "--max-line-bytes",
            "8",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .arg(&input)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let rows = String::from_utf8(output.stdout).unwrap();
    assert_eq!(rows.lines().count(), 1, "rows={rows}");
    assert!(
        serde_json::from_str::<serde_json::Value>(rows.trim())
            .unwrap()
            .is_array()
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("input line 2"), "stderr={stderr}");
    assert!(stderr.contains("maximum is 8"), "stderr={stderr}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_lines_reports_invalid_utf8_after_prior_valid_rows() {
    let root = fixture_dir("invalid-utf8-lines");
    let input = root.join("input.bin");
    fs::write(&input, b"test\n\xff\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-lines", "--no-config", "--morph-lexicon"])
        .arg(demo_morph())
        .arg(&input)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8(output.stdout).unwrap().lines().count(), 1);
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("input line 2 is not valid UTF-8"),
        "stderr={stderr}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_lines_bounds_cached_morphology_and_reports_oversized_record() {
    let root = fixture_dir("morph-ceiling");
    let cache = root.join("tiny.bincache");
    let compiled = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["compile-lexicon", "--input"])
        .arg(demo_morph())
        .arg("--output")
        .arg(&cache)
        .arg("--with-indexes")
        .output()
        .unwrap();
    assert!(compiled.status.success());
    let input = root.join("lines.txt");
    fs::write(&input, "приказа\nвстреча\nприказа встреча\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-lines",
            "--no-config",
            "--max-cached-morph-forms",
            "1",
            "--morph-lexicon",
        ])
        .arg(&cache)
        .arg(&input)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&output.stdout).lines().count(), 2);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("input line 3"), "stderr={stderr}");
    assert!(
        stderr.contains("2 unique morphology forms"),
        "stderr={stderr}"
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_lines_accepts_empty_stream_as_zero_records() {
    use std::process::Stdio;

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-lines", "--no-config", "--morph-lexicon"])
        .arg(demo_morph())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
}

#[test]
fn check_lines_crlf_framing_does_not_consume_payload_byte_budget() {
    let root = fixture_dir("crlf-byte-boundary");
    let input = root.join("input.txt");
    fs::write(&input, b"clean\r\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-lines",
            "--no-config",
            "--max-line-bytes",
            "5",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .arg(&input)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8(output.stdout).unwrap().lines().count(), 1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_lines_emits_final_record_without_terminal_newline() {
    let root = fixture_dir("unterminated-final-record");
    let input = root.join("input.txt");
    fs::write(&input, b"clean").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-lines", "--no-config", "--morph-lexicon"])
        .arg(demo_morph())
        .arg(&input)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap().lines().count(), 1);
    fs::remove_dir_all(root).unwrap();
}
