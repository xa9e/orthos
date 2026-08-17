use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir() -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "orthos-tree-file-list-{}-{nonce}",
        std::process::id()
    ))
}

#[test]
fn files_from_absolute_paths_do_not_treat_project_ancestor_name_as_excluded() {
    let outer = fixture_dir();
    let root = outer.join("build/actual-project");
    fs::create_dir_all(root.join("docs")).unwrap();
    let document = root.join("docs/guide.md");
    fs::write(&document, "Я незнаю.\n").unwrap();
    let list = root.join("paths.txt");
    fs::write(&list, format!("{}\n", document.display())).unwrap();
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--files-from",
            "paths.txt",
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
    assert!(String::from_utf8_lossy(&output.stdout).contains("guide.md"));

    fs::remove_dir_all(outer).unwrap();
}

#[test]
fn files_from_honors_multi_part_extension_filters() {
    let root = fixture_dir();
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("guide.ru.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("guide.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("paths.txt"), "guide.ru.md\nguide.md\n").unwrap();
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--files-from",
            "paths.txt",
            "--extension",
            "ru.md",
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
    let rows = String::from_utf8(output.stdout).unwrap();
    assert_eq!(rows.lines().count(), 1, "rows={rows}");
    assert!(rows.contains("guide.ru.md"));
    assert!(!rows.contains("guide.md\""));

    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn nul_files_from_accepts_non_utf8_filename_and_emits_lossless_path_uri() {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};

    let root = fixture_dir();
    fs::create_dir_all(&root).unwrap();
    let mut raw_name = b"guide-".to_vec();
    raw_name.push(0xff);
    raw_name.extend_from_slice(b".md");
    let name = std::ffi::OsString::from_vec(raw_name.clone());
    let path = root.join(&name);
    fs::write(&path, "Я незнаю.\n").unwrap();
    let mut list = name.as_bytes().to_vec();
    list.push(0);
    fs::write(root.join("paths.bin"), list).unwrap();
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--files-from",
            "paths.bin",
            "--null",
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
    let row: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        row["path_uri"].as_str().unwrap().contains("guide-%FF.md"),
        "row={row}"
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn files_from_git_root_relative_paths_work_from_nested_directory() {
    let root = fixture_dir();
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::create_dir_all(root.join("docs/nested")).unwrap();
    fs::write(root.join("README.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("docs/nested/paths.txt"), "README.md\n").unwrap();
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--files-from",
            "paths.txt",
            "--format",
            "jsonl",
            "--morph-lexicon",
        ])
        .arg(&morph)
        .current_dir(root.join("docs/nested"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let row: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(row["path_uri"], "README.md");

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn files_from_prefers_existing_cwd_path_over_git_root_fallback() {
    let root = fixture_dir();
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::create_dir_all(root.join("docs/nested")).unwrap();
    fs::write(root.join("same.md"), "Корневой файл.\n").unwrap();
    fs::write(root.join("docs/nested/same.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("docs/nested/paths.txt"), "same.md\n").unwrap();
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--files-from",
            "paths.txt",
            "--format",
            "jsonl",
            "--morph-lexicon",
        ])
        .arg(&morph)
        .current_dir(root.join("docs/nested"))
        .output()
        .unwrap();
    assert!(output.status.success());
    let row: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(row["path_uri"], "docs/nested/same.md");
    assert!(!row["issues"].as_array().unwrap().is_empty());

    fs::remove_dir_all(root).unwrap();
}
