use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-fix-morph-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

#[test]
fn fix_can_fail_closed_before_emitting_or_writing_with_demo_morphology() {
    let root = fixture_dir("single");
    let path = root.join("doc.txt");
    let original = "Текст  с пробелом.\n";
    fs::write(&path, original).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "fix",
            "--no-config",
            "--in-place",
            "--require-production",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .arg(&path)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("production morphology is unavailable"),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn fix_tree_can_fail_closed_before_preview_or_write_with_demo_morphology() {
    let root = fixture_dir("tree");
    let path = root.join("doc.md");
    fs::write(&path, "Текст  с пробелом.\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "fix-tree",
            "--no-config",
            "--format",
            "jsonl",
            "--require-production",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .arg(&root)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("production morphology is unavailable")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn intentionally_empty_fix_tree_selection_skips_morphology_requirement() {
    let root = fixture_dir("empty");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "fix-tree",
            "--no-config",
            "--allow-empty",
            "--quiet",
            "--require-production",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
    fs::remove_dir_all(root).unwrap();
}
