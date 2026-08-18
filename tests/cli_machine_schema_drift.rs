use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn root() -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-machine-schema-drift-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

#[test]
fn actual_issue_keys_match_the_formal_machine_schema() {
    let path = root().join("doc.txt");
    fs::write(&path, "Текст  с пробелом.\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check",
            "--no-config",
            "--profile",
            "strict",
            "--rule-id",
            "ru.typography.multiple_spaces",
            "--format",
            "json",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .arg(&path)
        .output()
        .unwrap();
    assert!(output.status.success());
    let issues: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let issue = issues[0].as_object().unwrap();

    let schema = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("protocol-schema")
        .output()
        .unwrap();
    assert!(schema.status.success());
    let schema: serde_json::Value = serde_json::from_slice(&schema.stdout).unwrap();
    let definition = &schema["$defs"]["issue"];
    let declared = definition["properties"].as_object().unwrap();
    for key in issue.keys() {
        assert!(
            declared.contains_key(key),
            "issue key `{key}` missing from schema"
        );
    }
    for required in definition["required"].as_array().unwrap() {
        let key = required.as_str().unwrap();
        assert!(
            issue.contains_key(key),
            "required schema key `{key}` missing from issue"
        );
    }
    assert_eq!(definition["additionalProperties"], false);

    let _ = fs::remove_file(path);
}
