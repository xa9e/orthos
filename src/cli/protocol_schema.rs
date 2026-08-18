const MACHINE_CONTRACT_VERSION: u32 = 1;
const MACHINE_CONTRACT_SCHEMA_ID: &str = "urn:orthos:schema:machine:v1";
const MACHINE_CONTRACT_V1_SCHEMA: &str =
    include_str!("../../data/protocol/orthos-machine-v1.schema.json");

fn protocol_schema_cmd() -> Result<()> {
    let schema: serde_json::Value = serde_json::from_str(MACHINE_CONTRACT_V1_SCHEMA)
        .context("embedded Orthos machine-contract JSON Schema is invalid")?;
    if schema.get("$id").and_then(serde_json::Value::as_str) != Some(MACHINE_CONTRACT_SCHEMA_ID) {
        anyhow::bail!(
            "embedded machine-contract schema id drift: expected {MACHINE_CONTRACT_SCHEMA_ID}"
        );
    }
    let declared_error_codes = schema
        .pointer("/$defs/error/properties/code/enum")
        .and_then(serde_json::Value::as_array)
        .context("embedded machine-contract schema is missing the check-jsonl error-code enum")?;
    let declared_error_codes = declared_error_codes
        .iter()
        .map(|value| value.as_str().context("machine-contract error code must be a string"))
        .collect::<Result<Vec<_>>>()?;
    if declared_error_codes != CHECK_JSONL_ERROR_CODES {
        anyhow::bail!("embedded machine-contract check-jsonl error-code enum drift");
    }
    for pointer in [
        "/$defs/request/properties/version/const",
        "/$defs/successResponse/properties/version/const",
        "/$defs/errorResponse/properties/version/const",
    ] {
        let declared = schema
            .pointer(pointer)
            .and_then(serde_json::Value::as_u64)
            .context("embedded machine-contract schema is missing a protocol version const")?;
        if declared != u64::from(CHECK_JSONL_PROTOCOL_VERSION) {
            anyhow::bail!("embedded machine-contract protocol version drift at {pointer}");
        }
    }
    out!("{MACHINE_CONTRACT_V1_SCHEMA}");
    flush_cli_stdout();
    Ok(())
}
