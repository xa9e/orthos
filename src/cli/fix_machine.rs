fn fix_stage_rows(fixed: &orthos::PostconditionSafeFixClosure) -> Vec<serde_json::Value> {
    fixed
        .stages()
        .iter()
        .map(|stage| {
            serde_json::json!({
                "source_sha256": sha256_text(stage.source_text()),
                "result_sha256": sha256_text(stage.result_text()),
                "applied": stage.applied(),
            })
        })
        .collect()
}
