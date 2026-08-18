use std::process::Command;

#[test]
fn list_rules_default_remains_tsv_and_sorted() {
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["list-rules", "--no-config"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let lines = String::from_utf8(output.stdout).unwrap();
    assert!(!lines.is_empty());
    assert!(lines.lines().all(|line| line.split('\t').count() == 8));
    let ids = lines
        .lines()
        .map(|line| line.split('\t').next().unwrap().to_owned())
        .collect::<Vec<_>>();
    let mut sorted = ids.clone();
    sorted.sort();
    assert_eq!(ids, sorted);
}

#[test]
fn list_rules_json_is_structured_sorted_and_filterable() {
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "list-rules",
            "--no-config",
            "--format",
            "json",
            "--severity",
            "warning",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|row| row["severity"] == "warning"));
    assert!(rows.iter().all(|row| row["rule_id"].is_string()));
    assert!(
        rows.iter()
            .all(|row| row["required_capabilities"].is_array())
    );
    let ids = rows
        .iter()
        .map(|row| row["rule_id"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert!(ids.windows(2).all(|pair| pair[0] <= pair[1]));
}
