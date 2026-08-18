use std::process::Command;

fn command_json(command: &str) -> serde_json::Value {
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg(command)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn machine_info_is_versioned_json_and_describes_pipeline_contracts() {
    let info = command_json("machine-info");

    assert_eq!(info["machine_info_version"], 1);
    assert_eq!(info["machine_contract_version"], 1);
    assert_eq!(
        info["schemas"]["machine_info"]["json_pointer"],
        "#/$defs/machineInfo"
    );
    assert_eq!(
        info["schemas"]["machine_info"]["schema_id"],
        "urn:orthos:schema:machine:v1"
    );
    assert_eq!(
        info["schemas"]["diagnostics"]["fix_output_json_pointer"],
        "#/$defs/fixOutput"
    );
    assert_eq!(
        info["schemas"]["operational"]["doctor_report_json_pointer"],
        "#/$defs/doctorReport"
    );
    assert_eq!(
        info["schemas"]["project_config"]["schema_id"],
        "urn:orthos:schema:project-config:v1"
    );
    assert_eq!(info["orthos_version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(info["exit_codes"]["success"], 0);
    assert_eq!(info["exit_codes"]["error"], 1);
    assert_eq!(info["exit_codes"]["findings_threshold_reached"], 2);
    assert_eq!(info["streams"]["machine_payload"], "stdout");
    assert_eq!(info["streams"]["operational_messages"], "stderr");
    assert_eq!(info["media_types"]["jsonl"], "application/x-ndjson");
    assert_eq!(info["media_types"]["sarif"], "application/sarif+json");
    assert_eq!(info["text_encoding"], "utf-8");
    assert_eq!(
        info["issue_coordinates"]["span"],
        "utf8-byte-offsets-half-open"
    );
    assert_eq!(info["interfaces"]["check_jsonl"]["protocol_version"], 1);
    assert_eq!(
        info["interfaces"]["check_jsonl"]["request_json_schema_pointer"],
        "#/$defs/request"
    );
    assert_eq!(
        info["interfaces"]["check_jsonl"]["success_json_schema_pointer"],
        "#/$defs/successResponse"
    );
    assert_eq!(
        info["interfaces"]["check_jsonl"]["error_json_schema_pointer"],
        "#/$defs/errorResponse"
    );
    assert_eq!(
        info["interfaces"]["debug"]["output"],
        serde_json::json!(["json"])
    );
    assert_eq!(
        info["interfaces"]["debug"]["json_schema_pointer"],
        "#/$defs/debugOutput"
    );
    assert_eq!(
        info["interfaces"]["doctor"]["output"],
        serde_json::json!(["human", "json"])
    );
    assert!(info["interfaces"]["morph_status"]["supports_morphology_requirements"] == true);
    assert_eq!(
        info["interfaces"]["morph_status"]["requirement_failure_mode"],
        "report-then-exit-1"
    );
    assert_eq!(
        info["interfaces"]["doctor"]["requirement_failure_mode"],
        "report-then-exit-1"
    );
    assert!(info["interfaces"]["check_jsonl"]["flushes_each_response"] == true);
    assert_eq!(
        info["interfaces"]["check_jsonl"]["default_max_request_bytes"],
        4 * 1024 * 1024
    );
    assert_eq!(
        info["interfaces"]["check_jsonl"]["default_max_cached_morph_forms"],
        250_000
    );
    assert_eq!(
        info["interfaces"]["check_tree"]["output"],
        serde_json::json!(["human", "jsonl", "sarif-2.1.0"])
    );
    assert_eq!(info["interfaces"]["check_tree"]["sarif_version"], "2.1.0");
    assert_eq!(
        info["interfaces"]["check_tree"]["sarif_schema"],
        "https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/sarif-schema-2.1.0.json"
    );
    assert_eq!(info["interfaces"]["check_tree"]["supports_quiet"], true);
    assert_eq!(
        info["interfaces"]["check_tree"]["jsonl_cardinality"],
        "one-row-per-selected-file"
    );
    assert_eq!(
        info["interfaces"]["check_tree"]["jsonl_schema_pointer"],
        "#/$defs/checkTreeRow"
    );
    assert_eq!(
        info["interfaces"]["fix_tree"]["jsonl_schema_pointer"],
        "#/$defs/fixTreeRow"
    );
    assert!(info["interfaces"]["fix_tree"]["replayable_verified_stage_fixes"] == true);
    assert_eq!(
        info["interfaces"]["fix_tree"]["content_hash_fields"],
        serde_json::json!(["source_sha256", "result_sha256"])
    );
    assert!(info["interfaces"]["fix_tree"]["supports_morphology_requirements"] == true);
    assert!(info["interfaces"]["fix"]["supports_morphology_requirements"] == true);
    assert_eq!(
        info["interfaces"]["fix"]["default_output"],
        "corrected-text"
    );
    assert_eq!(
        info["interfaces"]["fix"]["output"],
        serde_json::json!(["corrected-text", "json", "file", "in-place"])
    );
    assert_eq!(
        info["interfaces"]["fix"]["json_schema_pointer"],
        "#/$defs/fixOutput"
    );
    assert!(info["interfaces"]["fix"]["replayable_verified_stage_fixes"] == true);
    assert_eq!(
        info["interfaces"]["fix"]["content_hash_fields"],
        serde_json::json!(["source_sha256", "result_sha256"])
    );
    assert_eq!(info["interfaces"]["fix"]["supports_quiet"], true);
    assert_eq!(
        info["interfaces"]["fix"]["mutation_atomicity"],
        "single-file-atomic-replace"
    );
    assert_eq!(info["interfaces"]["fix"]["supports_fail_on_changes"], true);
    assert!(info["interfaces"]["fix_tree"]["supports_fail_on_changes"] == true);
    assert_eq!(
        info["interfaces"]["fix_tree"]["mutation_atomicity"],
        "per-file-atomic-replace-after-global-plan"
    );
    assert_eq!(info["interfaces"]["fix_tree"]["global_transaction"], false);
    assert_eq!(
        info["interfaces"]["check"]["json_schema_pointer"],
        "#/$defs/checkOutput"
    );
    assert_eq!(
        info["interfaces"]["plan"]["json_schema_pointer"],
        "#/$defs/executionPlan"
    );
    assert_eq!(
        info["interfaces"]["list_rules"]["json_schema_pointer"],
        "#/$defs/ruleListOutput"
    );
    assert_eq!(
        info["interfaces"]["explain"]["json_schema_pointer"],
        "#/$defs/explainOutput"
    );
    assert_eq!(
        info["interfaces"]["check_jsonl"]["output_cardinality"],
        "one-response-per-input-record"
    );
    assert_eq!(info["interfaces"]["check_jsonl"]["ordering"], "input-order");
    assert_eq!(
        info["interfaces"]["check_jsonl"]["resource_lifecycle"],
        "rules-and-morphology-loaded-once-per-process"
    );
    assert_eq!(
        info["interfaces"]["check_tree"]["ordering"],
        "deterministic-path-order"
    );
    assert_eq!(info["interfaces"]["check_tree"]["content_sha256"], true);
    assert_eq!(
        info["interfaces"]["check_lines"]["output_cardinality"],
        "one-row-per-input-line"
    );
    assert!(info["interfaces"]["check_lines"]["flushes_each_response"] == true);
    assert_eq!(
        info["interfaces"]["check_lines"]["record_error_mode"],
        "process-error-after-prior-flushed-rows"
    );
    assert_eq!(
        info["interfaces"]["check_jsonl"]["record_error_mode"],
        "structured-correlated-error-response-and-continue"
    );
    assert_eq!(
        info["interfaces"]["check_jsonl"]["startup_error_mode"],
        "stderr-and-process-exit-1-before-responses"
    );
    assert!(info["interfaces"]["check_jsonl"]["binary_cache_requires_current_indexes"] == true);
    assert_eq!(
        info["interfaces"]["check_lines"]["default_max_line_bytes"],
        4 * 1024 * 1024
    );
    assert!(info["interfaces"]["check_lines"]["binary_cache_requires_current_indexes"] == true);
    assert_eq!(
        info["schemas"]["diagnostics"]["fix_tree_row_json_pointer"],
        "#/$defs/fixTreeRow"
    );
}

#[test]
fn machine_info_protocol_version_matches_protocol_schema() {
    let info = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("machine-info")
        .output()
        .unwrap();
    let schema = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("protocol-schema")
        .output()
        .unwrap();
    assert!(info.status.success());
    assert!(schema.status.success());
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).unwrap();
    let schema: serde_json::Value = serde_json::from_slice(&schema.stdout).unwrap();
    assert_eq!(
        info["schemas"]["check_jsonl"]["protocol_version"],
        schema["$defs"]["request"]["properties"]["version"]["const"]
    );
}

#[test]
fn machine_info_top_level_shape_matches_its_embedded_schema_definition() {
    let info = command_json("machine-info");
    let schema = command_json("protocol-schema");
    let definition = &schema["$defs"]["machineInfo"];

    let actual = info
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    let declared = definition["properties"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        actual, declared,
        "machine-info fields drifted from its schema"
    );

    for required in definition["required"].as_array().unwrap() {
        let key = required.as_str().unwrap();
        assert!(
            info.get(key).is_some(),
            "required machine-info field `{key}` missing"
        );
    }
}

#[test]
fn machine_info_marks_only_schema_backed_interfaces_as_machine_v1() {
    let info = command_json("machine-info");
    let interfaces = info["interfaces"].as_object().unwrap();
    let schema = command_json("protocol-schema");
    for (name, interface) in interfaces {
        let stability = interface["stability"].as_str().unwrap();
        assert_eq!(stability, "machine-v1", "interface={name}");
        assert!(
            interface.get("json_schema_pointer").is_some()
                || interface.get("jsonl_schema_pointer").is_some()
                || interface.get("request_json_schema_pointer").is_some(),
            "machine-v1 interface `{name}` must expose its schema contract"
        );
        for key in [
            "json_schema_pointer",
            "jsonl_schema_pointer",
            "request_json_schema_pointer",
            "success_json_schema_pointer",
            "error_json_schema_pointer",
        ] {
            if let Some(pointer) = interface[key].as_str() {
                assert!(
                    schema.pointer(pointer.trim_start_matches('#')).is_some(),
                    "interface={name} pointer={pointer}"
                );
            }
        }
    }
}
