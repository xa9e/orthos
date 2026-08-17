use std::fs;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch_path(label: &str, extension: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "orthos-{label}-{}-{nonce}.{extension}",
        std::process::id()
    ))
}

fn assert_clean_after_consumer_closes(mut command: Command) {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn orthos");

    let mut stdout = child.stdout.take().expect("piped stdout");
    let mut first_byte = [0u8; 1];
    stdout
        .read_exact(&mut first_byte)
        .expect("read first output byte");
    drop(stdout);

    let output = child.wait_with_output().expect("wait for orthos");
    assert!(
        output.status.success(),
        "status={:?}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn check_json_exits_cleanly_when_consumer_closes_pipe() {
    let input = scratch_path("broken-pipe-check", "txt");
    fs::write(&input, "слово ,\n".repeat(500)).expect("write noisy input");
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
    command
        .args(["check", "--format", "json", "--morph-lexicon"])
        .arg(&demo)
        .arg(&input);
    assert_clean_after_consumer_closes(command);
    let _ = fs::remove_file(&input);
}

#[test]
fn check_tree_jsonl_exits_cleanly_when_consumer_closes_pipe() {
    let input = scratch_path("broken-pipe-tree", "md");
    fs::write(&input, "слово ,\n".repeat(500)).expect("write noisy input");
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
    command
        .args(["check-tree", "--format", "jsonl", "--morph-lexicon"])
        .arg(&demo)
        .arg(&input);
    assert_clean_after_consumer_closes(command);
    let _ = fs::remove_file(&input);
}

#[test]
fn check_lines_exits_cleanly_when_consumer_closes_pipe() {
    let input = scratch_path("broken-pipe-lines", "txt");
    fs::write(&input, "слово ,\n".repeat(500)).expect("write noisy input");
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
    command
        .args(["check-lines", "--morph-lexicon"])
        .arg(&demo)
        .arg(&input);
    assert_clean_after_consumer_closes(command);
    let _ = fs::remove_file(&input);
}

#[test]
fn fix_output_exits_cleanly_when_consumer_closes_pipe() {
    let input = scratch_path("broken-pipe-fix", "txt");
    fs::write(&input, "слово ,\n".repeat(500)).expect("write noisy input");
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
    command
        .args(["fix", "--profile", "strict", "--morph-lexicon"])
        .arg(&demo)
        .arg(&input);
    assert_clean_after_consumer_closes(command);
    let _ = fs::remove_file(&input);
}
