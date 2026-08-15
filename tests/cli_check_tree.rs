use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir() -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!("orthos-check-tree-{}-{nonce}", std::process::id()))
}

#[test]
fn check_tree_reports_visible_markdown_diagnostics_with_one_command() {
    let root = fixture_dir();
    fs::create_dir_all(root.join("nested")).unwrap();
    fs::write(root.join("clean.md"), "Сервис работает.\n").unwrap();
    fs::write(
        root.join("nested/dirty.md"),
        "Я незнаю, почему сервис упал.\n",
    )
    .unwrap();
    fs::write(root.join("nested/ignored.txt"), "Я незнаю.\n").unwrap();
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");
    let rules = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("rules");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree"])
        .arg(&root)
        .arg("--rules")
        .arg(&rules)
        .arg("--morph-lexicon")
        .arg(&morph)
        .args(["--extension", "md"])
        .args(["--format", "jsonl"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = String::from_utf8(output.stdout).unwrap();
    let reports = rows
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(reports.len(), 2);
    assert_eq!(
        reports
            .iter()
            .map(|row| row["issues"].as_array().unwrap().len())
            .sum::<usize>(),
        1
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_tree_can_fail_ci_when_diagnostics_exist() {
    let root = fixture_dir();
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("dirty.md"), "Я незнаю.\n").unwrap();
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");
    let rules = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("rules");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree"])
        .arg(&root)
        .arg("--rules")
        .arg(&rules)
        .arg("--morph-lexicon")
        .arg(&morph)
        .args(["--fail-on", "warning"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    fs::remove_dir_all(root).unwrap();
}
