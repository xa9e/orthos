use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir() -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path =
        std::env::temp_dir().join(format!("orthos-ci-workflow-{}-{nonce}", std::process::id()));
    fs::create_dir_all(&path).unwrap();
    path
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn run_files_from(
    root: &std::path::Path,
    stdin: &[u8],
    morph: &std::path::Path,
) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--files-from",
            "-",
            "--null",
            "--allow-empty",
            "--jobs",
            "2",
            "--morph-lexicon",
        ])
        .arg(morph)
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    child.wait_with_output().unwrap()
}

fn production_morph(root: &std::path::Path) -> std::path::PathBuf {
    let raw = root.join("tiny.tsv");
    let cache = root.join("tiny.bincache");
    fs::write(
        &raw,
        concat!(
            "я\tя\tPRON\tcase=nom|number=sing\n",
            "знаю\tзнать\tVERB\tnumber=sing\n",
        ),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["compile-lexicon", "--input"])
        .arg(&raw)
        .arg("--output")
        .arg(&cache)
        .arg("--with-indexes")
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::write(format!("{}.version", cache.display()), "morph-cache-v2\n").unwrap();
    cache
}

#[test]
fn init_plus_files_from_is_a_fail_closed_changed_files_ci_workflow() {
    let root = fixture_dir();
    let init = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("init")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(init.status.success());

    let empty = run_files_from(&root, b"", &demo_morph());
    assert!(
        empty.status.success(),
        "{}",
        String::from_utf8_lossy(&empty.stderr)
    );

    let morph = production_morph(&root);
    fs::write(root.join("README.md"), "Я незнаю.\n").unwrap();
    let findings = run_files_from(&root, b"README.md\0", &morph);
    assert_eq!(findings.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&findings.stdout).contains("ru.orthography.ne_"));

    fs::remove_dir_all(root).unwrap();
}
