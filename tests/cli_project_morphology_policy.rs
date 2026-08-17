use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-project-morph-policy-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn write_strict_policy(root: &std::path::Path) {
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\nmorphology:\n  require_production: true\n  require_indexes: true\n",
    )
    .unwrap();
}

#[test]
fn allow_empty_tree_shard_does_not_require_morphology() {
    let root = fixture_dir("empty");
    write_strict_policy(&root);
    fs::write(root.join("empty.txt"), "").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--allow-empty",
            "--files-from",
            "empty.txt",
            "--format",
            "sarif",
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
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["runs"][0]["results"].as_array().unwrap().is_empty());

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn nonempty_tree_shard_still_enforces_morphology_policy() {
    let root = fixture_dir("nonempty");
    write_strict_policy(&root);
    fs::write(root.join("doc.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("paths.txt"), "doc.md\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--allow-empty",
            "--files-from",
            "paths.txt",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("project morphology policy"),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn allow_empty_fix_tree_shard_also_skips_morphology_setup() {
    let root = fixture_dir("fix-empty");
    write_strict_policy(&root);
    fs::write(root.join("empty.txt"), "").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "fix-tree",
            "--allow-empty",
            "--files-from",
            "empty.txt",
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
    assert!(String::from_utf8_lossy(&output.stderr).contains("0/0 files"));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn project_policy_rejects_wrong_or_unversioned_release() {
    let root = fixture_dir("release-pin");
    fs::write(
        root.join(".orthos.yaml"),
        "version: 1\nmorphology:\n  require_production: true\n  require_indexes: true\n  release: morph-cache-v2\n",
    )
    .unwrap();
    fs::write(root.join("doc.md"), "Я незнаю.\n").unwrap();
    let raw = root.join("tiny.tsv");
    let cache = root.join("tiny.bincache");
    fs::write(&raw, "я\tя\tPRON\tcase=nom|number=sing\n").unwrap();
    let compiled = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["compile-lexicon", "--input"])
        .arg(&raw)
        .arg("--output")
        .arg(&cache)
        .arg("--with-indexes")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(compiled.status.success());

    for marker in [None, Some("old-release\n")] {
        let marker_path = std::path::PathBuf::from(format!("{}.version", cache.display()));
        match marker {
            Some(value) => fs::write(&marker_path, value).unwrap(),
            None => {
                let _ = fs::remove_file(&marker_path);
            }
        }
        let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args(["check-tree", "doc.md", "--morph-lexicon"])
            .arg(&cache)
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("release mismatch"),
            "stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fs::write(format!("{}.version", cache.display()), "morph-cache-v2\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree", "doc.md", "--morph-lexicon"])
        .arg(&cache)
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );

    fs::remove_dir_all(root).unwrap();
}
