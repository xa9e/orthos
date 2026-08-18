use std::fs;
use std::io::Write as _;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir() -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-custom-cache-name-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn check_and_check_jsonl_use_rlm2_magic_for_custom_cache_filename() {
    let root = fixture_dir();
    let source = root.join("tiny.tsv");
    let cache = root.join("morphology.rlm2");
    fs::write(
        &source,
        concat!(
            "я\tя\tPRON\tcase=nom|number=sing\n",
            "знаю\tзнать\tVERB\tnumber=sing\n",
        ),
    )
    .unwrap();
    let compiled = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["compile-lexicon", "--input"])
        .arg(&source)
        .arg("--output")
        .arg(&cache)
        .arg("--with-indexes")
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );

    let mut checked = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check",
            "--no-config",
            "--format",
            "json",
            "--morph-lexicon",
        ])
        .arg(&cache)
        .arg("--require-production")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    checked
        .stdin
        .take()
        .unwrap()
        .write_all("Я знаю.\n".as_bytes())
        .unwrap();
    let checked = checked.wait_with_output().unwrap();
    assert!(
        checked.status.success(),
        "{}",
        String::from_utf8_lossy(&checked.stderr)
    );
    let _: serde_json::Value = serde_json::from_slice(&checked.stdout).unwrap();

    let mut streamed = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-jsonl", "--no-config", "--morph-lexicon"])
        .arg(&cache)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    streamed
        .stdin
        .take()
        .unwrap()
        .write_all("{\"version\":1,\"id\":1,\"text\":\"Я знаю.\"}\n".as_bytes())
        .unwrap();
    let streamed = streamed.wait_with_output().unwrap();
    assert!(
        streamed.status.success(),
        "{}",
        String::from_utf8_lossy(&streamed.stderr)
    );
    let response: serde_json::Value = serde_json::from_slice(&streamed.stdout).unwrap();
    assert_eq!(response["id"], 1);
    assert!(response["issues"].is_array());

    fs::remove_dir_all(root).unwrap();
}
