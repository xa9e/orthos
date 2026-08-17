use serde_json::Value;
use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-fix-tree-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir(&path).expect("fixture directory creates");
    path
}

fn fix_tree_command(input: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
    command
        .arg("fix-tree")
        .arg(input)
        .arg("--rules")
        .arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("rules"))
        .arg("--profile")
        .arg("strict");
    command
}

fn jsonl_rows(bytes: &[u8]) -> Vec<Value> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(|line| serde_json::from_str(line).expect("valid JSONL row"))
        .collect()
}

#[test]
fn fix_tree_preview_reports_verified_changes_without_writing() {
    let root = fixture_dir("preview");
    let dirty = root.join("dirty.md");
    let clean = root.join("clean.md");
    fs::write(&dirty, "Текст  с лишним пробелом.\n").unwrap();
    fs::write(&clean, "Сервис работает стабильно.\n").unwrap();

    let output = fix_tree_command(&root)
        .arg("--format")
        .arg("jsonl")
        .arg("--fail-on-changes")
        .output()
        .expect("fix-tree executes");

    assert_eq!(
        output.status.code(),
        Some(2),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(&dirty).unwrap(),
        "Текст  с лишним пробелом.\n"
    );
    let rows = jsonl_rows(&output.stdout);
    assert_eq!(rows.len(), 2);
    let dirty_row = rows
        .iter()
        .find(|row| row["path"].as_str().unwrap().ends_with("/dirty.md"))
        .unwrap();
    assert_eq!(dirty_row["changed"], true);
    assert_eq!(dirty_row["written"], false);
    assert!(dirty_row["applied_fixes"].as_u64().unwrap() >= 1);
    let clean_row = rows
        .iter()
        .find(|row| row["path"].as_str().unwrap().ends_with("/clean.md"))
        .unwrap();
    assert_eq!(clean_row["changed"], false);
    assert!(String::from_utf8_lossy(&output.stderr).contains("Would change 1/2 files"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn fix_tree_in_place_writes_only_changed_files() {
    let root = fixture_dir("in-place");
    let dirty = root.join("dirty.md");
    let clean = root.join("clean.md");
    fs::write(&dirty, "Текст  с лишним пробелом.\n").unwrap();
    fs::write(&clean, "Сервис работает стабильно.\n").unwrap();
    let clean_before = fs::metadata(&clean).unwrap().modified().unwrap();

    let output = fix_tree_command(&root)
        .arg("--in-place")
        .arg("--format")
        .arg("jsonl")
        .output()
        .expect("fix-tree executes");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(&dirty).unwrap(),
        "Текст с лишним пробелом.\n"
    );
    assert_eq!(
        fs::read_to_string(&clean).unwrap(),
        "Сервис работает стабильно.\n"
    );
    assert_eq!(
        fs::metadata(&clean).unwrap().modified().unwrap(),
        clean_before
    );
    let rows = jsonl_rows(&output.stdout);
    let dirty_row = rows
        .iter()
        .find(|row| row["path"].as_str().unwrap().ends_with("/dirty.md"))
        .unwrap();
    assert_eq!(dirty_row["written"], true);
    assert!(String::from_utf8_lossy(&output.stderr).contains("Changed 1/2 files"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn fix_tree_read_failure_happens_before_any_write() {
    let root = fixture_dir("read-failure");
    let dirty = root.join("a-dirty.md");
    fs::write(&dirty, "Текст  с лишним пробелом.\n").unwrap();
    fs::write(root.join("z-invalid.md"), [0xff, 0xfe, 0xfd]).unwrap();

    let output = fix_tree_command(&root)
        .arg("--in-place")
        .output()
        .expect("fix-tree executes");

    assert!(!output.status.success());
    assert_eq!(
        fs::read_to_string(&dirty).unwrap(),
        "Текст  с лишним пробелом.\n"
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("failed to read"));
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn fix_tree_in_place_preserves_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let root = fixture_dir("permissions");
    let dirty = root.join("dirty.md");
    fs::write(&dirty, "Текст  с лишним пробелом.\n").unwrap();
    fs::set_permissions(&dirty, fs::Permissions::from_mode(0o640)).unwrap();

    let output = fix_tree_command(&root)
        .arg("--in-place")
        .output()
        .expect("fix-tree executes");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::metadata(&dirty).unwrap().permissions().mode() & 0o777,
        0o640
    );
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn fix_tree_in_place_rejects_explicit_symlink_file() {
    use std::os::unix::fs::symlink;

    let root = fixture_dir("symlink");
    let target = root.join("target.md");
    let link = root.join("link.md");
    fs::write(&target, "Текст  с лишним пробелом.\n").unwrap();
    symlink(&target, &link).unwrap();

    let output = fix_tree_command(&link)
        .arg("--in-place")
        .output()
        .expect("fix-tree executes");
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("refusing to atomically replace symbolic link")
    );
    assert_eq!(
        fs::read_to_string(&target).unwrap(),
        "Текст  с лишним пробелом.\n"
    );
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn fix_tree_reuses_checker_and_runs_closure_rounds_per_file() {
    let root = fixture_dir("closure");
    fs::create_dir_all(&root).unwrap();
    let staged = root.join("staged.md");
    let government = root.join("government.md");
    fs::write(&staged, "Github недоступна.\n").unwrap();
    fs::write(&government, "Воркер работает с база.\n").unwrap();
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let morph = manifest.join("data/lexicon/demo_morph.tsv");
    let rules = manifest.join("rules");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["fix-tree"])
        .arg(&root)
        .arg("--rules")
        .arg(&rules)
        .arg("--morph-lexicon")
        .arg(&morph)
        .args(["--extension", "md", "--in-place"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read_to_string(&staged).unwrap(), "GitHub недоступен.\n");
    assert_eq!(
        fs::read_to_string(&government).unwrap(),
        "Воркер работает с базой.\n"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn fix_tree_document_parallelism_preserves_preview_order_and_content() {
    let root = fixture_dir("parallel-preview");
    for (name, text) in [
        ("03.md", "слово , слово\n"),
        ("01.md", "текст , текст\n"),
        ("02.md", "пример , пример\n"),
        ("04.md", "данные , данные\n"),
    ] {
        fs::write(root.join(name), text).unwrap();
    }
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");
    let run = |jobs: &str| {
        Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args(["fix-tree"])
            .arg(&root)
            .args(["--jobs", jobs, "--format", "jsonl", "--morph-lexicon"])
            .arg(&morph)
            .output()
            .unwrap()
    };
    let serial = run("1");
    let parallel = run("4");
    assert!(
        serial.status.success(),
        "{}",
        String::from_utf8_lossy(&serial.stderr)
    );
    assert!(
        parallel.status.success(),
        "{}",
        String::from_utf8_lossy(&parallel.stderr)
    );
    assert_eq!(parallel.stdout, serial.stdout);

    for name in ["01.md", "02.md", "03.md", "04.md"] {
        assert!(fs::read_to_string(root.join(name)).unwrap().contains(" , "));
    }
    fs::remove_dir_all(root).unwrap();
}
