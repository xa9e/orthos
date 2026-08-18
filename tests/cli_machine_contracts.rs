use std::fs;
use std::io::Write as _;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn root() -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-machine-contracts-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn common_args() -> [&'static str; 4] {
    [
        "--no-config",
        "--profile",
        "strict",
        "--rule-id=ru.typography.multiple_spaces",
    ]
}

#[test]
fn all_json_check_transports_emit_the_same_issue_objects() {
    let root = root();
    let path = root.join("doc.txt");
    let text = "Текст  с пробелом.";
    fs::write(&path, text).unwrap();
    let morph = demo_morph();

    let check = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("check")
        .args(common_args())
        .args(["--format", "json", "--morph-lexicon"])
        .arg(&morph)
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let check_issues: serde_json::Value = serde_json::from_slice(&check.stdout).unwrap();

    let lines = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("check-lines")
        .args(common_args())
        .arg("--morph-lexicon")
        .arg(&morph)
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        lines.status.success(),
        "{}",
        String::from_utf8_lossy(&lines.stderr)
    );
    let line_issues: serde_json::Value = serde_json::from_slice(&lines.stdout).unwrap();
    assert_eq!(line_issues, check_issues);

    let request = serde_json::json!({"version": 1, "id": "same", "text": text});
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("check-jsonl")
        .args(common_args())
        .arg("--morph-lexicon")
        .arg(&morph)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(child.stdin.take().unwrap(), "{request}").unwrap();
    let stream = child.wait_with_output().unwrap();
    assert!(
        stream.status.success(),
        "{}",
        String::from_utf8_lossy(&stream.stderr)
    );
    let stream: serde_json::Value = serde_json::from_slice(&stream.stdout).unwrap();
    assert_eq!(stream["id"], "same");
    assert_eq!(stream["issues"], check_issues);

    let tree = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("check-tree")
        .args(common_args())
        .args(["--format", "jsonl", "--quiet", "--morph-lexicon"])
        .arg(&morph)
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        tree.status.success(),
        "{}",
        String::from_utf8_lossy(&tree.stderr)
    );
    let tree: serde_json::Value = serde_json::from_slice(&tree.stdout).unwrap();
    assert_eq!(tree["issues"], check_issues);

    let issue = &check_issues[0];
    for field in [
        "rule_id", "severity", "message", "span", "start", "end", "excerpt",
    ] {
        assert!(
            !issue[field].is_null(),
            "required issue field `{field}` missing: {issue}"
        );
    }

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn machine_info_matches_real_transport_names_and_schemas() {
    let info = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("machine-info")
        .output()
        .unwrap();
    assert!(info.status.success());
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).unwrap();
    let interfaces = info["interfaces"].as_object().unwrap();
    for name in [
        "check",
        "check_lines",
        "check_jsonl",
        "check_tree",
        "fix",
        "fix_tree",
    ] {
        assert!(interfaces.contains_key(name), "missing interface {name}");
    }
    assert_eq!(
        info["schemas"]["check_jsonl"]["command"],
        "orthos protocol-schema"
    );
}

#[test]
fn machine_info_coordinate_contract_matches_unicode_issue_offsets() {
    let text = "😀 слово , тест.";
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check",
            "--no-config",
            "--profile",
            "strict",
            "--rule-id",
            "ru.punctuation.no_space_before_mark",
            "--format",
            "json",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    write!(child.stdin.take().unwrap(), "{text}").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let issues: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let issue = &issues[0];

    // The diagnostic span includes the ASCII space before the comma. The emoji
    // proves byte offsets and display/code-point columns intentionally diverge.
    assert_eq!(issue["span"]["start"], 15);
    assert_eq!(issue["span"]["end"], 17);
    assert_eq!(issue["start"]["line"], 1);
    assert_eq!(issue["start"]["column"], 8);
    assert_eq!(issue["end"]["column"], 10);

    let info = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("machine-info")
        .output()
        .unwrap();
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).unwrap();
    assert_eq!(
        info["issue_coordinates"]["span"],
        "utf8-byte-offsets-half-open"
    );
    assert_eq!(
        info["issue_coordinates"]["line_column"],
        "one-based-unicode-scalar-values"
    );
}

#[test]
fn fix_tree_jsonl_shape_is_covered_by_protocol_schema() {
    let root = root();
    let path = root.join("fix.txt");
    fs::write(&path, "Текст  с пробелом.\n").unwrap();
    let morph = demo_morph();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "fix-tree",
            "--no-config",
            "--profile",
            "strict",
            "--rule-id",
            "ru.typography.multiple_spaces",
            "--format",
            "jsonl",
            "--quiet",
            "--morph-lexicon",
        ])
        .arg(&morph)
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let row: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(row["changed"], true);
    assert_eq!(row["written"], false);
    assert_eq!(row["applied_fixes"], 1);

    let schema = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("protocol-schema")
        .output()
        .unwrap();
    assert!(schema.status.success());
    let schema: serde_json::Value = serde_json::from_slice(&schema.stdout).unwrap();
    let definition = &schema["$defs"]["fixTreeRow"];
    let required = definition["required"].as_array().unwrap();
    for key in row.as_object().unwrap().keys() {
        assert!(
            definition["properties"].get(key).is_some(),
            "fix-tree JSONL key `{key}` missing from schema"
        );
    }
    for required_key in required {
        let key = required_key.as_str().unwrap();
        assert!(
            !row[key].is_null(),
            "required fix-tree field `{key}` missing"
        );
    }

    fs::remove_dir_all(root).unwrap();
}
