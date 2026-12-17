use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-sarif-paths-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn sarif_command(root: &std::path::Path, path: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
    command
        .args([
            "check-tree",
            "--format",
            "sarif",
            "--profile",
            "strict",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .arg(path)
        .current_dir(root);
    command
}

#[test]
fn check_tree_sarif_uses_file_uri_for_absolute_path_outside_working_directory() {
    let root = fixture_dir("absolute-cwd");
    let outside = fixture_dir("absolute-file");
    let path = outside.join("space name.md");
    fs::write(&path, "Я незнаю.\n").unwrap();

    let output = sarif_command(&root, &path).output().unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let uri = report["runs"][0]["results"][0]["locations"][0]["physicalLocation"]
        ["artifactLocation"]["uri"]
        .as_str()
        .unwrap();
    assert!(uri.starts_with("file://"), "uri={uri}");
    assert!(uri.contains("space%20name.md"), "uri={uri}");

    fs::remove_dir_all(root).unwrap();
    fs::remove_dir_all(outside).unwrap();
}

#[test]
fn check_tree_sarif_paths_are_git_root_relative_from_nested_cwd() {
    let root = fixture_dir("git-root");
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::create_dir_all(root.join("docs/nested")).unwrap();
    fs::write(root.join("README.md"), "Я незнаю.\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "../../README.md",
            "--format",
            "sarif",
            "--profile",
            "strict",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(root.join("docs/nested"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["runs"][0]["results"][0]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "README.md"
    );

    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn check_tree_sarif_percent_encodes_non_utf8_path_bytes() {
    use std::os::unix::ffi::OsStringExt;

    let root = fixture_dir("non-utf8");
    let mut name = b"bad-".to_vec();
    name.push(0xff);
    name.extend_from_slice(b".md");
    let path = root.join(std::ffi::OsString::from_vec(name));
    fs::write(&path, "Я незнаю.\n").unwrap();

    let output = sarif_command(&root, &path).output().unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let uri = report["runs"][0]["results"][0]["locations"][0]["physicalLocation"]
        ["artifactLocation"]["uri"]
        .as_str()
        .unwrap();
    assert!(uri.contains("bad-%FF.md"), "uri={uri}");

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_tree_sarif_columns_use_unicode_code_points() {
    let root = fixture_dir("unicode-columns");
    // Emoji occupies four UTF-8 bytes, two UTF-16 code units, but one Unicode
    // code point. The punctuation issue starts at visual/code-point column 9.
    fs::write(root.join("emoji.md"), "😀 слово , тест.\n").unwrap();

    let output = sarif_command(&root, std::path::Path::new("emoji.md"))
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["runs"][0]["columnKind"], "unicodeCodePoints");
    let issue = report["runs"][0]["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|result| result["ruleId"] == "ru.punctuation.no_space_before_mark")
        .expect("spacing issue");
    assert_eq!(
        issue["locations"][0]["physicalLocation"]["region"]["startColumn"],
        8
    );

    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn git_snapshot_reports_keep_git_paths_despite_unstaged_symlinks() {
    use std::os::unix::fs::symlink;

    let root = fixture_dir("git-snapshot-uri");
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .args([
                "-c",
                "user.name=Orthos",
                "-c",
                "user.email=test@example.invalid",
            ])
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    git(&["init", "-q"]);
    git(&["commit", "--allow-empty", "-qm", "base"]);
    let doc = root.join("my doc.md");
    fs::write(&doc, "Я незнаю.\n").unwrap();
    git(&["add", "my doc.md"]);
    git(&["commit", "-qm", "change"]);
    fs::write(&doc, "Я незнаю , что делать.\n").unwrap();
    git(&["add", "my doc.md"]);
    // Neither snapshot refers to the link or its clean destination.
    fs::write(root.join("other.md"), "Чистый текст.\n").unwrap();
    fs::remove_file(&doc).unwrap();
    symlink("other.md", &doc).unwrap();

    for selector in [&["--staged"][..], &["--changed-from", "HEAD~1"][..]] {
        let report = |format: &str| -> serde_json::Value {
            let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
                .arg("check-tree")
                .args(selector)
                .args(["--format", format, "--morph-lexicon"])
                .arg(demo_morph())
                .current_dir(&root)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            serde_json::from_slice(&output.stdout).unwrap()
        };
        let jsonl = report("jsonl");
        let sarif = report("sarif");
        let run = &sarif["runs"][0];
        let uri = "my%20doc.md";
        assert_eq!(jsonl["path_uri"], uri);
        assert_eq!(run["artifacts"][0]["location"]["uri"], uri);
        assert_eq!(
            run["artifacts"][0]["hashes"]["sha-256"],
            jsonl["content_sha256"]
        );
        let results = run["results"].as_array().unwrap();
        assert!(!results.is_empty());
        for result in results {
            assert_eq!(
                result["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
                uri
            );
        }
    }

    fs::remove_dir_all(root).unwrap();
}
