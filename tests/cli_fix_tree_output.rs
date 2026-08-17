use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "orthos-fix-tree-output-{label}-{}-{nonce}",
        std::process::id()
    ))
}

#[test]
fn fix_tree_quiet_suppresses_normal_summary() {
    let root = fixture_dir("quiet");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("bad.md"), "слово , тест.\n").unwrap();
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "fix-tree",
            ".",
            "--quiet",
            "--format",
            "jsonl",
            "--morph-lexicon",
        ])
        .arg(&morph)
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!output.stdout.is_empty());

    fs::remove_dir_all(root).unwrap();
}
