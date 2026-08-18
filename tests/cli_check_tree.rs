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

#[test]
fn explicit_exclude_dir_extends_instead_of_replacing_builtin_exclusions() {
    let root = fixture_dir();
    fs::create_dir_all(root.join("generated")).unwrap();
    fs::create_dir_all(root.join("node_modules")).unwrap();
    fs::create_dir_all(root.join(".pytest_cache")).unwrap();
    fs::create_dir_all(root.join("build")).unwrap();
    fs::write(root.join("visible.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("generated/generated.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("node_modules/vendor.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join(".pytest_cache/README.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("build/generated.md"), "Я незнаю.\n").unwrap();
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree"])
        .arg(&root)
        .args([
            "--exclude-dir",
            "generated",
            "--format",
            "jsonl",
            "--morph-lexicon",
        ])
        .arg(&morph)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = String::from_utf8(output.stdout).unwrap();
    let reports = rows.lines().collect::<Vec<_>>();
    assert_eq!(reports.len(), 1, "rows={reports:?}");
    assert!(reports[0].contains("visible.md"));
    assert!(!reports[0].contains("node_modules"));
    assert!(!reports[0].contains("generated"));
    assert!(!reports[0].contains(".pytest_cache"));
    assert!(!reports[0].contains("build"));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn explicit_file_inside_builtin_excluded_directory_is_still_checked() {
    let root = fixture_dir();
    fs::create_dir_all(root.join("build")).unwrap();
    let generated = root.join("build/generated.md");
    fs::write(&generated, "Я незнаю.\n").unwrap();
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree", "--format", "jsonl", "--morph-lexicon"])
        .arg(&morph)
        .arg(&generated)
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("generated.md"), "stdout={stdout}");

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_tree_fails_closed_on_empty_selection_unless_explicitly_allowed() {
    let root = fixture_dir();
    fs::create_dir_all(&root).unwrap();

    let rejected = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree"])
        .arg(&root)
        .output()
        .unwrap();
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("matched no files"));

    let allowed = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree"])
        .arg(&root)
        .args(["--allow-empty", "--format", "jsonl"])
        .output()
        .unwrap();
    assert!(
        allowed.status.success(),
        "{}",
        String::from_utf8_lossy(&allowed.stderr)
    );
    assert!(allowed.stdout.is_empty());

    let sarif = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree"])
        .arg(&root)
        .args(["--allow-empty", "--format", "sarif", "--quiet"])
        .output()
        .unwrap();
    assert!(
        sarif.status.success(),
        "{}",
        String::from_utf8_lossy(&sarif.stderr)
    );
    assert!(sarif.stderr.is_empty());
    let report: serde_json::Value = serde_json::from_slice(&sarif.stdout).unwrap();
    assert_eq!(report["version"], "2.1.0");
    assert_eq!(report["runs"][0]["results"], serde_json::json!([]));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_tree_document_parallelism_preserves_exact_jsonl_order() {
    let root = fixture_dir();
    fs::create_dir_all(&root).unwrap();
    for (name, text) in [
        ("03.md", "Я незнаю.\n"),
        ("01.md", "слово , слово\n"),
        ("02.md", "Сервис работает.\n"),
        ("04.md", "Девочка пришёл.\n"),
    ] {
        fs::write(root.join(name), text).unwrap();
    }
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");
    let run = |jobs: &str| {
        Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args(["check-tree"])
            .arg(&root)
            .args(["--jobs", jobs, "--format", "jsonl", "--morph-lexicon"])
            .arg(&morph)
            .output()
            .unwrap()
    };
    let serial = run("1");
    let parallel = run("4");
    assert!(serial.status.success());
    assert!(parallel.status.success());
    assert_eq!(parallel.stdout, serial.stdout);

    let invalid = run("0");
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("at least 1"));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_tree_reports_a_summary_on_stderr_even_when_clean() {
    let root = fixture_dir();
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("clean.md"), "Сервис работает.\n").unwrap();
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree", ".", "--format", "jsonl", "--morph-lexicon"])
        .arg(&morph)
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("Checked 1 file;"), "stderr={stderr}");
    assert!(stderr.contains("0 issues"), "stderr={stderr}");

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_tree_quiet_suppresses_normal_summary_but_not_machine_output() {
    let root = fixture_dir();
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("bad.md"), "Я незнаю.\n").unwrap();
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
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
    assert!(output.status.success());
    assert!(
        output.stderr.is_empty(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let row: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(row["path_uri"], "bad.md");
    assert!(!row["issues"].as_array().unwrap().is_empty());

    fs::remove_dir_all(root).unwrap();
}
