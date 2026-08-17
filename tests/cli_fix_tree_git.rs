use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-fix-tree-git-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn fix_tree_rejects_git_snapshot_selectors() {
    let root = fixture_dir("snapshot");
    fs::create_dir_all(root.join(".git")).unwrap();
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    for args in [vec!["--staged"], vec!["--changed-from", "HEAD~1"]] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
        command
            .arg("fix-tree")
            .args(&args)
            .arg("--morph-lexicon")
            .arg(&morph);
        let output = command.current_dir(&root).output().unwrap();
        assert!(!output.status.success(), "args={args:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("does not rewrite Git snapshots"),
            "stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fs::remove_dir_all(root).unwrap();
}
