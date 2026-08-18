use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-files-from-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

#[test]
fn check_tree_reads_newline_path_lists_and_keeps_explicit_nondefault_extensions() {
    let root = fixture_dir("lines");
    fs::write(root.join("a file.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("b.rst"), "слово , слово\n").unwrap();
    fs::write(root.join("paths.txt"), "b.rst\r\na file.md\r\nb.rst\r\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--files-from",
            "paths.txt",
            "--extension",
            "md,rst",
            "--format",
            "jsonl",
        ])
        .arg("--morph-lexicon")
        .arg(demo_morph())
        .current_dir(&root)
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
    assert!(reports[0]["path"].as_str().unwrap().ends_with("a file.md"));
    assert!(reports[1]["path"].as_str().unwrap().ends_with("b.rst"));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_tree_accepts_nul_delimited_paths_from_stdin() {
    let root = fixture_dir("nul");
    fs::write(root.join("a.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("b.md"), "Девочка пришёл.\n").unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--files-from",
            "-",
            "--null",
            "--format",
            "jsonl",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"b.md\0a.md\0")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = String::from_utf8(output.stdout).unwrap();
    let paths = rows
        .lines()
        .map(|line| {
            serde_json::from_str::<serde_json::Value>(line).unwrap()["path"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect::<Vec<_>>();
    assert!(paths[0].ends_with("a.md"));
    assert!(paths[1].ends_with("b.md"));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn tree_command_without_inputs_fails_closed_but_allow_empty_is_explicit() {
    let root = fixture_dir("empty");
    let rejected = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("check-tree")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("has no inputs"));

    let allowed = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-tree", "--allow-empty", "--format", "jsonl"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(allowed.status.success());
    assert!(allowed.stdout.is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn nul_files_from_supports_non_utf8_unix_paths() {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};

    let root = fixture_dir("non-utf8");
    let name = std::ffi::OsString::from_vec(b"bad-\xff.md".to_vec());
    let path = root.join(&name);
    fs::write(&path, "Я незнаю.\n").unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--files-from",
            "-",
            "--null",
            "--format",
            "human",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = name.as_os_str().as_bytes().to_vec();
    input.push(0);
    child.stdin.take().unwrap().write_all(&input).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("ru.orthography.ne_"));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn files_from_respects_extension_and_directory_filters() {
    let root = fixture_dir("filters");
    fs::create_dir_all(root.join("generated")).unwrap();
    fs::write(root.join("keep.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("skip.rs"), "Я незнаю.\n").unwrap();
    fs::write(root.join("generated/skip.md"), "Я незнаю.\n").unwrap();
    fs::write(
        root.join("paths.txt"),
        "keep.md\nskip.rs\ngenerated/skip.md\ngenerated\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--files-from",
            "paths.txt",
            "--exclude-dir",
            "generated",
            "--format",
            "jsonl",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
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
    assert!(reports[0].contains("keep.md"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn files_from_stdin_may_be_selected_only_once() {
    use std::io::Write as _;
    use std::process::Stdio;

    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--no-config",
            "--files-from",
            "-",
            "--files-from",
            "-",
            "--format",
            "jsonl",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"missing.txt\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("--files-from - may be specified only once"),
        "stderr={stderr}"
    );
}
