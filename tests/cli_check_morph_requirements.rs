use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn root(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-check-morph-requirements-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn production_cache(root: &std::path::Path, release: &str) -> std::path::PathBuf {
    let cache = root.join("tiny.bincache");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["compile-lexicon", "--input"])
        .arg(demo_morph())
        .arg("--output")
        .arg(&cache)
        .arg("--with-indexes")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::write(
        format!("{}.version", cache.display()),
        format!("{release}\n"),
    )
    .unwrap();
    cache
}

#[test]
fn check_can_fail_closed_on_production_requirements_without_project_config() {
    let root = root("single-demo");
    let input = root.join("doc.txt");
    fs::write(&input, "Я незнаю.\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check",
            "--no-config",
            "--format",
            "json",
            "--require-production",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .arg(&input)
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
fn check_accepts_pinned_indexed_production_requirements() {
    let root = root("single-production");
    let input = root.join("doc.txt");
    fs::write(&input, "Я незнаю.\n").unwrap();
    let cache = production_cache(&root, "single-v1");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check",
            "--no-config",
            "--format",
            "json",
            "--require-production",
            "--require-indexes",
            "--require-release",
            "single-v1",
            "--morph-lexicon",
        ])
        .arg(&cache)
        .arg(&input)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let issues: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(issues.is_array());

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_tree_enforces_direct_requirements_only_when_documents_are_selected() {
    let root = root("tree");
    fs::write(root.join("doc.md"), "Я незнаю.\n").unwrap();

    let rejected = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--no-config",
            "doc.md",
            "--require-production",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert_eq!(rejected.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&rejected.stderr).contains("production morphology is unavailable")
    );

    fs::write(root.join("empty.txt"), "").unwrap();
    let empty = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--no-config",
            "--files-from",
            "empty.txt",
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
        empty.status.success(),
        "{}",
        String::from_utf8_lossy(&empty.stderr)
    );
    assert!(empty.stdout.is_empty());
    assert!(empty.stderr.is_empty());

    fs::remove_dir_all(root).unwrap();
}
