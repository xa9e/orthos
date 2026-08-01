use std::io::{BufRead, Read, Write};

// Bumped whenever the on-disk key space changes; RLM2 keys are ё-folded.
const CACHE_MAGIC: &[u8; 4] = b"RLM2";
const LEGACY_CACHE_MAGIC: &[u8; 4] = b"RLM1";
const CACHE_INDEX_MAGIC: &[u8; 4] = b"RLI3";
const LEGACY_CACHE_INDEX_MAGIC: &[u8; 4] = b"RLI2";
const CACHE_LEMMA_INDEX_MAGIC: &[u8; 4] = b"RLL1";
const CACHE_IO_BUFFER_BYTES: usize = 8 * 1024 * 1024;

impl MorphLexicon {
    pub fn save_cache(&self, path: impl AsRef<Path>) -> anyhow::Result<()> {
        let path = path.as_ref();
        let mut file = std::io::BufWriter::with_capacity(
            CACHE_IO_BUFFER_BYTES,
            fs::File::create(path)
                .map_err(|e| anyhow::anyhow!("create cache {}: {}", path.display(), e))?,
        );
        write_compact_cache(&self.entries, &self.metadata, &mut file, path)?;
        Ok(())
    }

    pub fn compile_sorted_tsv_cache(
        input: impl AsRef<Path>,
        output: impl AsRef<Path>,
    ) -> anyhow::Result<(usize, usize)> {
        let input = input.as_ref();
        let output = output.as_ref();
        let scan_metadata = DictionaryMetadata::curated_project(
            "project.sorted_tsv",
            format!("Sorted morphology TSV {}", input.display()),
        );
        let scan = scan_sorted_project_tsv(input, &scan_metadata.source_id)?;
        let source_id = scan
            .source_ids
            .iter()
            .next()
            .filter(|_| scan.source_ids.len() == 1)
            .cloned()
            .unwrap_or_else(|| scan_metadata.source_id.as_str().to_owned());
        let mut metadata = DictionaryMetadata::curated_project(
            source_id,
            format!("Compiled morphology from {}", input.display()),
        );
        metadata.entry_count = Some(scan.analysis_count);
        metadata.has_stress = scan.has_stress;
        if metadata.source_id.as_str() == "opencorpora" {
            metadata.name = "OpenCorpora morphology dictionary".to_owned();
            metadata.attribution = Some("OpenCorpora, CC BY-SA 3.0".to_owned());
        }

        let temp_path = output.with_file_name(format!(
            ".{}.{}.tmp",
            output
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("morph-cache"),
            std::process::id()
        ));
        let write_result = write_sorted_project_tsv_cache(
            input,
            &temp_path,
            scan.form_group_count,
            &metadata,
        );
        if let Err(error) = write_result {
            let _ = fs::remove_file(&temp_path);
            return Err(error);
        }
        fs::rename(&temp_path, output).map_err(|error| {
            anyhow::anyhow!(
                "replace compiled cache {}: {}",
                output.display(),
                error
            )
        })?;
        let _ = fs::remove_file(cache_index_path(output));
        let _ = fs::remove_file(cache_lemma_index_path(output));
        Ok((scan.form_group_count, scan.analysis_count))
    }

    pub fn load_cache(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let path = path.as_ref();
        let mut file = std::io::BufReader::with_capacity(
            CACHE_IO_BUFFER_BYTES,
            fs::File::open(path)
                .map_err(|e| anyhow::anyhow!("open cache {}: {}", path.display(), e))?,
        );
        read_compact_cache(&mut file, path)
    }

    pub fn load_cache_for_forms(
        path: impl AsRef<Path>,
        forms: &BTreeSet<String>,
    ) -> anyhow::Result<Self> {
        let path = path.as_ref();
        let normalized_forms = forms.iter().map(|form| morph_lookup_key(form)).collect::<BTreeSet<_>>();
        if let Ok(Some(indexed)) = read_compact_cache_indexed(path, &normalized_forms) {
            return Ok(indexed);
        }
        if ensure_compact_cache_indexes(path).is_ok()
            && let Ok(Some(indexed)) = read_compact_cache_indexed(path, &normalized_forms)
        {
            return Ok(indexed);
        }
        let mut file = std::io::BufReader::with_capacity(
            CACHE_IO_BUFFER_BYTES,
            fs::File::open(path)
                .map_err(|e| anyhow::anyhow!("open cache {}: {}", path.display(), e))?,
        );
        read_compact_cache_filtered(&mut file, path, Some(&normalized_forms))
    }
}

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

#[derive(Debug, Default)]
struct SortedProjectTsvScan {
    form_group_count: usize,
    analysis_count: usize,
    has_stress: bool,
    source_ids: BTreeSet<String>,
}

fn scan_sorted_project_tsv(
    input: &Path,
    fallback_source_id: &SourceId,
) -> anyhow::Result<SortedProjectTsvScan> {
    let file = std::io::BufReader::with_capacity(
        CACHE_IO_BUFFER_BYTES,
        fs::File::open(input)
            .map_err(|error| anyhow::anyhow!("open sorted TSV {}: {}", input.display(), error))?,
    );
    let mut scan = SortedProjectTsvScan::default();
    let mut previous_raw_form: Option<String> = None;
    for (line_index, line) in file.lines().enumerate() {
        let line = line.map_err(|error| {
            anyhow::anyhow!("read sorted TSV {}:{}: {}", input.display(), line_index + 1, error)
        })?;
        let Some(analysis) = parse_project_tsv_analysis(
            &line,
            line_index + 1,
            fallback_source_id,
            true,
        )? else {
            continue;
        };
        let raw_form = line.split('\t').next().unwrap_or_default().trim();
        if previous_raw_form
            .as_deref()
            .is_some_and(|previous| previous > raw_form)
        {
            anyhow::bail!(
                "sorted TSV {} is out of order at line {}: {:?} follows {:?}",
                input.display(),
                line_index + 1,
                raw_form,
                previous_raw_form
            );
        }
        if previous_raw_form.as_deref() != Some(raw_form) {
            scan.form_group_count += 1;
            previous_raw_form = Some(raw_form.to_owned());
        }
        scan.analysis_count += 1;
        scan.has_stress |= analysis.stress.availability == StressAvailability::Available;
        if let Some(source_id) = analysis.source_id {
            scan.source_ids.insert(source_id.as_str().to_owned());
        }
    }
    if scan.form_group_count > u32::MAX as usize {
        anyhow::bail!("too many form groups for RLM2 cache: {}", scan.form_group_count);
    }
    Ok(scan)
}

fn write_sorted_project_tsv_cache(
    input: &Path,
    output: &Path,
    form_group_count: usize,
    metadata: &DictionaryMetadata,
) -> anyhow::Result<()> {
    let input_file = std::io::BufReader::with_capacity(
        CACHE_IO_BUFFER_BYTES,
        fs::File::open(input)
            .map_err(|error| anyhow::anyhow!("open sorted TSV {}: {}", input.display(), error))?,
    );
    let output_file = fs::File::create(output)
        .map_err(|error| anyhow::anyhow!("create cache {}: {}", output.display(), error))?;
    let mut writer = std::io::BufWriter::with_capacity(CACHE_IO_BUFFER_BYTES, output_file);
    writer
        .write_all(CACHE_MAGIC)
        .map_err(|error| cache_err(output, error))?;
    write_u32(&mut writer, form_group_count as u32, output)?;

    let mut current_raw_form: Option<String> = None;
    let mut current_analyses = Vec::<MorphAnalysis>::new();
    for (line_index, line) in input_file.lines().enumerate() {
        let line = line.map_err(|error| {
            anyhow::anyhow!("read sorted TSV {}:{}: {}", input.display(), line_index + 1, error)
        })?;
        let Some(analysis) = parse_project_tsv_analysis(
            &line,
            line_index + 1,
            &metadata.source_id,
            true,
        )? else {
            continue;
        };
        let raw_form = line.split('\t').next().unwrap_or_default().trim();
        if current_raw_form.as_deref().is_some_and(|current| current != raw_form) {
            write_sorted_tsv_form_group(
                &mut writer,
                current_raw_form.as_deref().unwrap_or_default(),
                &current_analyses,
                output,
            )?;
            current_analyses.clear();
        }
        current_raw_form = Some(raw_form.to_owned());
        current_analyses.push(analysis);
    }
    if let Some(raw_form) = current_raw_form {
        write_sorted_tsv_form_group(&mut writer, &raw_form, &current_analyses, output)?;
    }
    write_cache_metadata(&mut writer, std::slice::from_ref(metadata), output)?;
    writer.flush().map_err(|error| cache_err(output, error))?;
    writer
        .get_ref()
        .sync_all()
        .map_err(|error| cache_err(output, error))?;
    Ok(())
}

fn write_sorted_tsv_form_group(
    writer: &mut impl Write,
    raw_form: &str,
    analyses: &[MorphAnalysis],
    output: &Path,
) -> anyhow::Result<()> {
    write_str(writer, &morph_lookup_key(raw_form), output)?;
    write_u32(writer, analyses.len() as u32, output)?;
    for analysis in analyses {
        write_analysis_record(writer, analysis, output)?;
    }
    Ok(())
}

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
