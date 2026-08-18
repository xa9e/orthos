use std::io::Write;
use std::process::{Command, Stdio};

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

#[test]
fn protocol_schema_output_is_the_canonical_repository_bytes() {
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("protocol-schema")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        include_bytes!("../data/protocol/orthos-machine-v1.schema.json")
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn protocol_schema_describes_check_jsonl_v1_envelopes() {
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("protocol-schema")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let schema: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    assert_eq!(
        schema["$defs"]["request"]["properties"]["version"]["const"],
        1
    );
    assert_eq!(
        schema["$defs"]["machineInfo"]["properties"]["machine_info_version"]["const"],
        1
    );
    assert_eq!(
        schema["$defs"]["successResponse"]["properties"]["version"]["const"],
        1
    );
    assert_eq!(schema["$defs"]["request"]["additionalProperties"], false);
    assert_eq!(schema["$defs"]["checkOutput"]["type"], "array");
    assert_eq!(
        schema["$defs"]["checkTreeRow"]["required"],
        serde_json::json!(["path", "path_uri", "content_sha256", "issues"])
    );
    assert_eq!(
        schema["$defs"]["fixTreeRow"]["required"],
        serde_json::json!([
            "path",
            "path_uri",
            "changed",
            "written",
            "source_sha256",
            "result_sha256",
            "applied_fixes",
            "stages",
            "stage_fixes",
            "skipped"
        ])
    );
    let error_codes = schema["$defs"]["error"]["properties"]["code"]["enum"]
        .as_array()
        .unwrap();
    for code in [
        "invalid_json",
        "invalid_utf8",
        "invalid_request",
        "unsupported_version",
        "request_too_large",
        "check_failed",
    ] {
        assert!(
            error_codes.iter().any(|value| value == code),
            "missing {code}"
        );
    }
}

#[test]
fn protocol_schema_covers_real_success_response_shape() {
    let schema_output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("protocol-schema")
        .output()
        .unwrap();
    assert!(schema_output.status.success());
    let schema: serde_json::Value = serde_json::from_slice(&schema_output.stdout).unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-jsonl",
            "--no-config",
            "--profile",
            "strict",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"{\"version\":1,\"id\":\"schema-check\",\"text\":\"\xD0\xAF \xD0\xBD\xD0\xB5\xD0\xB7\xD0\xBD\xD0\xB0\xD1\x8E.\"}\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let response: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        response["version"],
        schema["$defs"]["successResponse"]["properties"]["version"]["const"]
    );

    let response_properties = schema["$defs"]["successResponse"]["properties"]
        .as_object()
        .unwrap();
    for key in response.as_object().unwrap().keys() {
        assert!(
            response_properties.contains_key(key),
            "response key `{key}` missing from schema"
        );
    }
    let issue_properties = schema["$defs"]["issue"]["properties"].as_object().unwrap();
    for issue in response["issues"].as_array().unwrap() {
        for key in issue.as_object().unwrap().keys() {
            assert!(
                issue_properties.contains_key(key),
                "issue key `{key}` missing from schema"
            );
        }
    }
}

#[test]
fn protocol_schema_covers_real_error_response_shape() {
    let schema_output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("protocol-schema")
        .output()
        .unwrap();
    assert!(schema_output.status.success());
    let schema: serde_json::Value = serde_json::from_slice(&schema_output.stdout).unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-jsonl", "--no-config", "--morph-lexicon"])
        .arg(demo_morph())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"not-json\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let response: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(response["id"], serde_json::Value::Null);
    assert_eq!(response["error"]["code"], "invalid_json");

    let response_properties = schema["$defs"]["errorResponse"]["properties"]
        .as_object()
        .unwrap();
    for key in response.as_object().unwrap().keys() {
        assert!(
            response_properties.contains_key(key),
            "error response key `{key}` missing from schema"
        );
    }
    let error_properties = schema["$defs"]["error"]["properties"].as_object().unwrap();
    for key in response["error"].as_object().unwrap().keys() {
        assert!(
            error_properties.contains_key(key),
            "error key `{key}` missing from schema"
        );
    }
}
