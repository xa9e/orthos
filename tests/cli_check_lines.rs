use serde_json::Value;
use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_input_path() -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "orthos-check-lines-{}-{nonce}.txt",
        std::process::id()
    ))
}

#[test]
fn check_lines_keeps_documents_and_coordinates_isolated() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let input = temp_input_path();
    fs::write(&input, "Текст  с лишним пробелом.\n\nТекст без ошибки.\n")
        .expect("line-isolated fixture writes");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("check-lines")
        .arg(&input)
        .arg("--rules")
        .arg(root.join("rules"))
        .arg("--profile")
        .arg("strict")
        .arg("--rule-id")
        .arg("ru.typography.multiple_spaces")
        .output()
        .expect("check-lines executes");
    let _ = fs::remove_file(input);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = String::from_utf8(output.stdout)
        .expect("UTF-8 output")
        .lines()
        .map(|line| serde_json::from_str::<Vec<Value>>(line).expect("JSON issue array"))
        .collect::<Vec<_>>();

    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].len(), 1);
    assert!(rows[1].is_empty());
    assert!(rows[2].is_empty());
    assert_eq!(rows[0][0]["rule_id"], "ru.typography.multiple_spaces");
    assert_eq!(rows[0][0]["start"]["line"], 1);
    assert_eq!(rows[0][0]["end"]["line"], 1);
}
