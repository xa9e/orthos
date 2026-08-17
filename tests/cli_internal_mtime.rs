use std::fs;
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};

#[test]
fn hidden_mtime_helper_sets_exact_timestamp_and_stays_out_of_help() {
    let path = std::env::temp_dir().join(format!("orthos-mtime-helper-{}.bin", std::process::id()));
    fs::write(&path, b"fixture").unwrap();
    let secs = 1_725_000_000u64;
    let nanos = 123_456_789u32;

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("__set-mtime")
        .arg(&path)
        .arg(secs.to_string())
        .arg(nanos.to_string())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let modified = fs::metadata(&path)
        .unwrap()
        .modified()
        .unwrap()
        .duration_since(UNIX_EPOCH)
        .unwrap();
    assert_eq!(modified, Duration::new(secs, nanos));

    let help = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(help.status.success());
    assert!(!String::from_utf8_lossy(&help.stdout).contains("__set-mtime"));
    let _ = fs::remove_file(path);
}

#[test]
fn hidden_mtime_helper_rejects_invalid_nanoseconds() {
    let path =
        std::env::temp_dir().join(format!("orthos-mtime-invalid-{}.bin", std::process::id()));
    fs::write(&path, b"fixture").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["__set-mtime"])
        .arg(&path)
        .args(["1", "1000000000"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("nanoseconds"));
    let _ = fs::remove_file(path);
}
