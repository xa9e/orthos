fn require_morph_status(
    report: &MorphStatusReport,
    require_production: bool,
    require_indexes: bool,
) -> Result<()> {
    if require_production && !report.production_ready {
        anyhow::bail!(
            "production morphology is unavailable; run `orthos morph-install` or pass the full cache with --morph-lexicon"
        );
    }
    if require_indexes && !report.indexes_ready {
        anyhow::bail!(
            "current morphology indexes are unavailable; run `orthos morph-install` to reinstall the verified cache set"
        );
    }
    Ok(())
}

fn require_morph_release(report: &MorphStatusReport, require_release: Option<&str>) -> Result<()> {
    if let Some(required_release) = require_release
        && report.release_tag.as_deref() != Some(required_release)
    {
        anyhow::bail!(
            "morphology release mismatch: required `{required_release}`, active `{}`",
            report.release_tag.as_deref().unwrap_or("unversioned")
        );
    }
    Ok(())
}

fn enforce_cli_morph_requirements(
    morph_lexicon: Option<PathBuf>,
    include_curated_supplement: bool,
    require_production: bool,
    require_indexes: bool,
    require_release: Option<&str>,
) -> Result<()> {
    if !require_production && !require_indexes && require_release.is_none() {
        return Ok(());
    }
    let discovered = morph_lexicon.is_none();
    let report = build_morph_status_report(morph_lexicon, include_curated_supplement);
    require_morph_status(&report, require_production, require_indexes)?;
    if discovered && !report.full_opencorpora {
        anyhow::bail!(
            "the discovered cache is not full OpenCorpora; run `orthos morph-install` and check ORTHOS_MORPH_CACHE"
        );
    }
    require_morph_release(&report, require_release)
}
