const PROJECT_CONFIG_SCHEMA: &str = include_str!("../../data/config/orthos-config.schema.json");

fn config_schema_cmd() -> Result<()> {
    // Parse once before emitting so a malformed checked-in schema cannot ship
    // silently. Re-serialize for deterministic pretty output.
    let schema: serde_json::Value = serde_json::from_str(PROJECT_CONFIG_SCHEMA)
        .context("embedded project config JSON Schema is invalid")?;
    outln!("{}", serde_json::to_string_pretty(&schema)?);
    Ok(())
}
