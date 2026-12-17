fn read_compact_cache<R: Read>(r: &mut R, path_for_err: &Path) -> anyhow::Result<MorphLexicon> {
    read_compact_cache_filtered(r, path_for_err, None)
}

fn read_compact_cache_filtered<R: Read>(
    r: &mut R,
    path_for_err: &Path,
    wanted_forms: Option<&BTreeSet<String>>,
) -> anyhow::Result<MorphLexicon> {
    let filtered = wanted_forms.is_some();
    let mut magic = [0u8; 4];
    r.read_exact(&mut magic).map_err(|e| cache_err(path_for_err, e))?;
    validate_cache_magic(&magic, path_for_err)?;
    let entry_count = read_u32(r, path_for_err)? as usize;
    let capacity = wanted_forms.map_or(entry_count, BTreeSet::len);
    let mut entries: HashMap<String, Vec<MorphAnalysis>> = HashMap::with_capacity(capacity);
    for _ in 0..entry_count {
        let raw_key = read_str(r, path_for_err)?;
        let key = morph_lookup_key(&raw_key);
        let analysis_count = read_u32(r, path_for_err)? as usize;
        let keep_entry = wanted_forms
            .map(|forms| forms.contains(&key))
            .unwrap_or(true);
        if !keep_entry {
            skip_analysis_records(r, analysis_count, path_for_err)?;
            continue;
        }
        let analyses = read_analysis_records(r, analysis_count, path_for_err)?;
        entries.entry(key).or_default().extend(analyses);
    }
    let mut metadata = read_cache_metadata(r, path_for_err)?;
    if filtered {
        let loaded_entries = entries.values().map(Vec::len).sum();
        for item in &mut metadata {
            item.entry_count = Some(loaded_entries);
        }
    }
    let capabilities = AnalyzerCapabilities::project_lexicon(&metadata);
    Ok(MorphLexicon::from_parts(entries, metadata, capabilities))
}

fn read_analysis_records<R: Read>(
    r: &mut R,
    count: usize,
    path_for_err: &Path,
) -> anyhow::Result<Vec<MorphAnalysis>> {
    let mut analyses = Vec::with_capacity(count);
    for _ in 0..count {
        let form = read_str(r, path_for_err)?;
        let lemma = read_str(r, path_for_err)?;
        let pos_byte = read_u8(r, path_for_err)?;
        let pos = PartOfSpeech::from_u8(pos_byte).unwrap_or(PartOfSpeech::Other);
        let tags_str = read_str(r, path_for_err)?;
        let lemma_id = read_opt_str(r, path_for_err)?.map(LemmaId::new);
        let paradigm_id = read_opt_str(r, path_for_err)?.map(ParadigmId::new);
        let source_id = read_opt_str(r, path_for_err)?.map(SourceId::new);
        let features = MorphFeatures::parse(&tags_str);
        analyses.push(
            MorphAnalysis::new(form, lemma, pos, features)
                .with_dictionary_refs(lemma_id, paradigm_id, source_id),
        );
    }
    Ok(analyses)
}

fn read_cache_metadata<R: Read>(
    r: &mut R,
    path_for_err: &Path,
) -> anyhow::Result<Vec<DictionaryMetadata>> {
    let meta_count = read_u32(r, path_for_err)? as usize;
    let meta_len = read_u32(r, path_for_err)? as usize;
    anyhow::ensure!(meta_len <= 16 * 1024 * 1024, "invalid morphology metadata size in {}", path_for_err.display());
    let mut meta_bytes = vec![0u8; meta_len];
    r.read_exact(&mut meta_bytes).map_err(|e| cache_err(path_for_err, e))?;
    let metadata: Vec<DictionaryMetadata> = serde_json::from_slice(&meta_bytes)
        .map_err(|e| anyhow::anyhow!("deserialize metadata from cache {}: {}", path_for_err.display(), e))?;
    if metadata.len() != meta_count {
        anyhow::bail!(
            "metadata count mismatch in {}: header={}, decoded={}",
            path_for_err.display(),
            meta_count,
            metadata.len()
        );
    }
    Ok(metadata)
}

fn skip_analysis_records<R: Read>(
    r: &mut R,
    count: usize,
    path_for_err: &Path,
) -> anyhow::Result<()> {
    for _ in 0..count {
        skip_str(r, path_for_err)?;
        skip_str(r, path_for_err)?;
        let _ = read_u8(r, path_for_err)?;
        skip_str(r, path_for_err)?;
        skip_opt_str(r, path_for_err)?;
        skip_opt_str(r, path_for_err)?;
        skip_opt_str(r, path_for_err)?;
    }
    Ok(())
}

fn validate_cache_magic(magic: &[u8; 4], path_for_err: &Path) -> anyhow::Result<()> {
    if magic == CACHE_MAGIC || magic == LEGACY_CACHE_MAGIC {
        return Ok(());
    }
    anyhow::bail!(
        "invalid cache magic in {}: expected RLM2 or legacy RLM1",
        path_for_err.display()
    )
}

fn cache_err(path: &Path, e: std::io::Error) -> anyhow::Error {
    anyhow::anyhow!("cache I/O error {}: {}", path.display(), e)
}

fn write_u32<W: Write>(w: &mut W, v: u32, p: &Path) -> anyhow::Result<()> {
    w.write_all(&v.to_le_bytes()).map_err(|e| cache_err(p, e))
}

fn write_u64<W: Write>(w: &mut W, v: u64, p: &Path) -> anyhow::Result<()> {
    w.write_all(&v.to_le_bytes()).map_err(|e| cache_err(p, e))
}

fn read_u32<R: Read>(r: &mut R, p: &Path) -> anyhow::Result<u32> {
    let mut buf = [0u8; 4];
    r.read_exact(&mut buf).map_err(|e| cache_err(p, e))?;
    Ok(u32::from_le_bytes(buf))
}

fn read_u64<R: Read>(r: &mut R, p: &Path) -> anyhow::Result<u64> {
    let mut buf = [0u8; 8];
    r.read_exact(&mut buf).map_err(|e| cache_err(p, e))?;
    Ok(u64::from_le_bytes(buf))
}

fn read_u8<R: Read>(r: &mut R, p: &Path) -> anyhow::Result<u8> {
    let mut buf = [0u8; 1];
    r.read_exact(&mut buf).map_err(|e| cache_err(p, e))?;
    Ok(buf[0])
}

fn write_str<W: Write>(w: &mut W, s: &str, p: &Path) -> anyhow::Result<()> {
    let bytes = s.as_bytes();
    write_u32(w, bytes.len() as u32, p)?;
    w.write_all(bytes).map_err(|e| cache_err(p, e))
}

fn read_str<R: Read>(r: &mut R, p: &Path) -> anyhow::Result<String> {
    let len = read_u32(r, p)? as usize;
    anyhow::ensure!(len <= 1024 * 1024, "invalid morphology field size in {}", p.display());
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).map_err(|e| cache_err(p, e))?;
    String::from_utf8(buf).map_err(|e| anyhow::anyhow!("utf8 in cache {}: {}", p.display(), e))
}

fn skip_str<R: Read>(r: &mut R, p: &Path) -> anyhow::Result<()> {
    let len = read_u32(r, p)? as usize;
    skip_bytes(r, len, p)
}

fn skip_bytes<R: Read>(r: &mut R, mut len: usize, p: &Path) -> anyhow::Result<()> {
    let mut buf = [0u8; 8192];
    while len > 0 {
        let take = len.min(buf.len());
        r.read_exact(&mut buf[..take]).map_err(|e| cache_err(p, e))?;
        len -= take;
    }
    Ok(())
}

fn write_opt_str<W: Write>(w: &mut W, opt: Option<&str>, p: &Path) -> anyhow::Result<()> {
    match opt {
        Some(s) => {
            w.write_all(&[1]).map_err(|e| cache_err(p, e))?;
            write_str(w, s, p)
        }
        None => {
            w.write_all(&[0]).map_err(|e| cache_err(p, e))?;
            Ok(())
        }
    }
}

fn read_opt_str<R: Read>(r: &mut R, p: &Path) -> anyhow::Result<Option<String>> {
    let flag = read_u8(r, p)?;
    if flag == 1 { Ok(Some(read_str(r, p)?)) } else { Ok(None) }
}

fn skip_opt_str<R: Read>(r: &mut R, p: &Path) -> anyhow::Result<()> {
    let flag = read_u8(r, p)?;
    if flag == 1 { skip_str(r, p) } else { Ok(()) }
}
