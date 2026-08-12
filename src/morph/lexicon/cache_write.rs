fn write_compact_cache<W: Write>(
    entries: &HashMap<String, Vec<MorphAnalysis>>,
    metadata: &[DictionaryMetadata],
    w: &mut W,
    path_for_err: &Path,
) -> anyhow::Result<()> {
    w.write_all(CACHE_MAGIC).map_err(|e| cache_err(path_for_err, e))?;
    write_u32(w, entries.len() as u32, path_for_err)?;
    let mut keys = entries.keys().collect::<Vec<_>>();
    keys.sort_unstable();
    for key in keys {
        let analyses = &entries[key];
        write_str(w, key, path_for_err)?;
        write_u32(w, analyses.len() as u32, path_for_err)?;
        for analysis in analyses {
            write_analysis_record(w, analysis, path_for_err)?;
        }
    }
    write_cache_metadata(w, metadata, path_for_err)
}

fn write_analysis_record<W: Write>(
    writer: &mut W,
    analysis: &MorphAnalysis,
    path_for_err: &Path,
) -> anyhow::Result<()> {
    write_str(writer, &analysis.form, path_for_err)?;
    write_str(writer, &analysis.lemma, path_for_err)?;
    writer
        .write_all(&[analysis.pos as u8])
        .map_err(|error| cache_err(path_for_err, error))?;
    let tags = analysis
        .features
        .raw_tags
        .iter()
        .cloned()
        .collect::<Vec<_>>()
        .join("|");
    write_str(writer, &tags, path_for_err)?;
    write_opt_str(
        writer,
        analysis.lemma_id.as_ref().map(|id| id.as_str()),
        path_for_err,
    )?;
    write_opt_str(
        writer,
        analysis.paradigm_id.as_ref().map(|id| id.as_str()),
        path_for_err,
    )?;
    write_opt_str(
        writer,
        analysis.source_id.as_ref().map(|id| id.as_str()),
        path_for_err,
    )
}

fn write_cache_metadata<W: Write>(
    writer: &mut W,
    metadata: &[DictionaryMetadata],
    path_for_err: &Path,
) -> anyhow::Result<()> {
    write_u32(writer, metadata.len() as u32, path_for_err)?;
    let metadata_bytes = serde_json::to_vec(metadata).map_err(|error| {
        anyhow::anyhow!(
            "serialize metadata for cache {}: {}",
            path_for_err.display(),
            error
        )
    })?;
    write_u32(writer, metadata_bytes.len() as u32, path_for_err)?;
    writer
        .write_all(&metadata_bytes)
        .map_err(|error| cache_err(path_for_err, error))?;
    Ok(())
}
