use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn root() -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-machine-recovery-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn machine_metadata_commands_work_beside_broken_project_config() {
    let root = root();
    fs::write(root.join(".orthos.yaml"), "version: [not-valid-yaml\n").unwrap();

    for command in ["machine-info", "protocol-schema", "config-schema"] {
        let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .arg(command)
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "command={command} stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
        let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(value.is_object());
    }

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn project_commands_still_fail_closed_on_broken_project_config() {
    let root = root();
    fs::write(root.join(".orthos.yaml"), "version: [not-valid-yaml\n").unwrap();
    fs::write(root.join("doc.txt"), "Текст.\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check", "doc.txt"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("project config"));

    fs::remove_dir_all(root).unwrap();
}
