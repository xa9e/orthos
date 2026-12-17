use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn root() -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-fix-tree-machine-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn fix_tree_jsonl_exposes_replayable_verified_stage_fixes() {
    use sha2::Digest as _;

    let root = root();
    let path = root.join("fix-stages.txt");
    let original = "Текст  с пробелом и слово , тест.\n";
    fs::write(&path, original).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "fix-tree",
            "--no-config",
            "--profile",
            "strict",
            "--format",
            "jsonl",
            "--quiet",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let row: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(row["source_sha256"].as_str().unwrap().len(), 64);
    assert_eq!(row["result_sha256"].as_str().unwrap().len(), 64);
    let stages = row["stage_fixes"].as_array().unwrap();
    assert_eq!(row["stages"].as_u64().unwrap() as usize, stages.len());
    let total = stages
        .iter()
        .map(|stage| stage["applied"].as_array().unwrap().len())
        .sum::<usize>();
    assert_eq!(row["applied_fixes"].as_u64().unwrap() as usize, total);

    let mut text = original.to_owned();
    for stage in stages {
        assert_eq!(
            stage["source_sha256"],
            format!("{:x}", sha2::Sha256::digest(text.as_bytes()))
        );
        let mut fixes = stage["applied"].as_array().unwrap().clone();
        fixes.sort_by_key(|fix| std::cmp::Reverse(fix["span"]["start"].as_u64().unwrap()));
        for fix in fixes {
            let start = fix["span"]["start"].as_u64().unwrap() as usize;
            let end = fix["span"]["end"].as_u64().unwrap() as usize;
            text.replace_range(start..end, fix["replacement"].as_str().unwrap());
        }
        assert_eq!(
            stage["result_sha256"],
            format!("{:x}", sha2::Sha256::digest(text.as_bytes()))
        );
    }
    assert_eq!(text, "Текст с пробелом и слово, тест.\n");
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn fix_tree_jsonl_preserves_non_utf8_path_identity_from_nul_file_list() {
    use std::io::Write as _;
    use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
    use std::process::Stdio;

    let root = root();
    let mut raw_name = b"fix-".to_vec();
    raw_name.push(0xff);
    raw_name.extend_from_slice(b".txt");
    let name = std::ffi::OsString::from_vec(raw_name);
    let path = root.join(&name);
    let original = "Текст  с пробелом.\n";
    fs::write(&path, original).unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "fix-tree",
            "--no-config",
            "--profile",
            "strict",
            "--rule-id",
            "ru.typography.multiple_spaces",
            "--files-from",
            "-",
            "--null",
            "--format",
            "jsonl",
            "--quiet",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut list = name.as_bytes().to_vec();
    list.push(0);
    child.stdin.take().unwrap().write_all(&list).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty(), "--quiet leaked to stderr");

    let row: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(row["changed"], true);
    assert_eq!(row["written"], false);
    let uri = row["path_uri"].as_str().unwrap();
    assert!(uri.contains("fix-%FF.txt"), "uri={uri}");
    assert!(
        !uri.contains('\u{fffd}'),
        "lossy replacement leaked into uri={uri}"
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), original);

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn fix_tree_plans_one_replacement_for_absolute_and_relative_aliases() {
    let root = root();
    let path = root.join("same.txt");
    fs::write(&path, "Текст  с пробелом.\n").unwrap();

    for apply in [false, true] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_orthos"));
        cmd.current_dir(&root)
            .args(["fix-tree", "--no-config", "--profile", "strict"])
            .args(["--format", "jsonl", "--morph-lexicon"])
            .arg(demo_morph())
            .arg("same.txt")
            .arg(&path);
        if apply {
            cmd.arg("--in-place");
        }
        let output = cmd.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let row: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(row["changed"], true);
        assert_eq!(row["written"], apply);
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), "Текст с пробелом.\n");
    fs::remove_dir_all(root).unwrap();
}
