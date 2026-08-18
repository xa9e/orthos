use std::process::{Command, Stdio};

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

#[test]
fn debug_can_fail_closed_before_machine_output_with_demo_morphology() {
    let child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "debug",
            "--no-config",
            "--require-production",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("production morphology is unavailable"),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
}
