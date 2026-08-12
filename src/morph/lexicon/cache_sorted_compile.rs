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
            MalformedLinePolicy::Reject,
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
            MalformedLinePolicy::Reject,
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
