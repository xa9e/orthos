use std::process::Command;

#[test]
fn completions_generate_for_supported_shells_and_include_real_commands() {
    for shell in ["bash", "zsh", "fish", "powershell", "elvish"] {
        let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args(["completions", shell])
            .env_remove("ORTHOS_HOME")
            .output()
            .expect("run completion generator");
        assert!(
            output.status.success(),
            "shell={shell} stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).expect("completion output is UTF-8");
        assert!(!stdout.is_empty(), "shell={shell}");
        assert!(stdout.contains("orthos"), "shell={shell}");
        assert!(stdout.contains("morph-install"), "shell={shell}");
        assert!(stdout.contains("check-tree"), "shell={shell}");
    }
}

#[test]
fn completions_do_not_require_project_config_or_morphology() {
    let root = std::env::temp_dir().join(format!("orthos-completions-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join(".orthos.yaml"), "definitely: invalid\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["completions", "bash"])
        .current_dir(&root)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn completions_reject_unknown_shells_via_clap() {
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["completions", "cmd.exe"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("invalid value"));
}
