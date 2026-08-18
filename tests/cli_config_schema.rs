use std::process::Command;

#[test]
fn config_schema_output_is_the_canonical_repository_bytes() {
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("config-schema")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        include_bytes!("../data/config/orthos-config.schema.json")
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn config_schema_is_valid_json_and_documents_tree_paths() {
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("config-schema")
        .output()
        .unwrap();
    assert!(output.status.success());
    let schema: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    assert_eq!(schema["properties"]["version"]["const"], 1);
    assert_eq!(
        schema["properties"]["tree"]["properties"]["paths"]["type"],
        "array"
    );
}

#[test]
fn config_schema_is_independent_of_broken_local_project_config() {
    let root = std::env::temp_dir().join(format!("orthos-config-schema-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join(".orthos.yaml"), "definitely: invalid\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("config-schema")
        .current_dir(&root)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(root);
    assert!(output.status.success());
}
