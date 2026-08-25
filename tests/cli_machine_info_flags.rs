use std::process::Command;

fn machine_info() -> serde_json::Value {
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("machine-info")
        .output()
        .unwrap();
    assert!(output.status.success());
    serde_json::from_slice(&output.stdout).unwrap()
}

fn help(subcommand: &str) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([subcommand, "--help"])
        .output()
        .unwrap();
    assert!(output.status.success(), "subcommand={subcommand}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn advertised_machine_capabilities_match_real_cli_flags() {
    let info = machine_info();
    let interfaces = info["interfaces"].as_object().unwrap();

    for (name, interface) in interfaces {
        let command = interface["command"].as_str().unwrap();
        let subcommand = command.strip_prefix("orthos ").unwrap();
        let help = help(subcommand);
        for (capability, flag) in [
            ("supports_fail_on", "--fail-on"),
            ("supports_quiet", "--quiet"),
            ("supports_fail_on_changes", "--fail-on-changes"),
        ] {
            if interface[capability] == true {
                assert!(help.contains(flag), "interface={name} missing {flag}");
            }
        }
        if interface["supports_morphology_requirements"] == true {
            for flag in [
                "--require-production",
                "--require-indexes",
                "--require-release",
            ] {
                assert!(help.contains(flag), "interface={name} missing {flag}");
            }
        }
    }
}

#[test]
fn advertised_stream_byte_limits_define_crlf_neutral_payload_counting() {
    let info = machine_info();
    let expected = "utf8-payload-bytes-excluding-lf-or-crlf-delimiter";
    for name in ["check_lines", "check_jsonl"] {
        assert_eq!(info["interfaces"][name]["byte_limit_semantics"], expected);
    }
}

#[test]
fn advertised_schema_hashes_match_exact_embedded_command_bytes() {
    use sha2::Digest as _;

    let info = machine_info();
    for (schema_name, command) in [
        ("machine_info", "protocol-schema"),
        ("project_config", "config-schema"),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .arg(command)
            .output()
            .unwrap();
        assert!(output.status.success());
        let actual = format!("{:x}", sha2::Sha256::digest(&output.stdout));
        assert_eq!(info["schemas"][schema_name]["sha256"], actual);
    }
}

#[test]
fn advertised_stream_framing_accepts_unterminated_final_record() {
    let info = machine_info();
    for name in ["check_lines", "check_jsonl"] {
        assert_eq!(
            info["interfaces"][name]["terminal_delimiter_required"],
            false
        );
    }
    assert_eq!(
        info["interfaces"]["check_jsonl"]["line_delimiters"],
        serde_json::json!(["lf", "crlf"])
    );
}
