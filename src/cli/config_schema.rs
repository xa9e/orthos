const PROJECT_CONFIG_SCHEMA_ID: &str = "urn:orthos:schema:project-config:v1";
const PROJECT_CONFIG_SCHEMA: &str = include_str!("../../data/config/orthos-config.schema.json");

fn config_schema_cmd() -> Result<()> {
    // Parse once before emitting so a malformed checked-in schema cannot ship
    // silently. Emit the canonical checked-in bytes after validation.
    let schema: serde_json::Value = serde_json::from_str(PROJECT_CONFIG_SCHEMA)
        .context("embedded project config JSON Schema is invalid")?;
    if schema.get("$id").and_then(serde_json::Value::as_str) != Some(PROJECT_CONFIG_SCHEMA_ID) {
        anyhow::bail!("embedded project-config schema id drift: expected {PROJECT_CONFIG_SCHEMA_ID}");
    }
    out!("{PROJECT_CONFIG_SCHEMA}");
    flush_cli_stdout();
    Ok(())
}
