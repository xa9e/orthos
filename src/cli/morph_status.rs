const DEFAULT_MORPH_CACHE_PATH: &str = "data/lexicon/opencorpora.bincache";

#[derive(Debug, serde::Serialize)]
struct MorphStatusReport {
    backend: &'static str,
    production_ready: bool,
    path: String,
    explicit_path: bool,
    exists: bool,
    bytes: Option<u64>,
    index_path: Option<String>,
    index_exists: bool,
    index_bytes: Option<u64>,
    lemma_index_path: Option<String>,
    lemma_index_exists: bool,
    lemma_index_bytes: Option<u64>,
    curated_project_supplement: bool,
    recommendation: Option<&'static str>,
}

fn morph_status_cmd(
    morph_lexicon: Option<PathBuf>,
    include_curated_supplement: bool,
    format: Format,
    require_production: bool,
) -> Result<()> {
    let explicit_path = morph_lexicon.is_some();
    let path = morph_lexicon.unwrap_or_else(|| PathBuf::from(DEFAULT_MORPH_CACHE_PATH));
    let exists = path.is_file();
    let is_binary_cache = path.extension().is_some_and(|ext| ext == "bincache");
    let production_ready = exists;
    let backend = if !exists && !explicit_path {
        "demo-fallback"
    } else if !exists {
        "missing-explicit-source"
    } else if is_binary_cache {
        "binary-cache"
    } else {
        "explicit-lexicon"
    };

    let (index_path, index_exists, index_bytes, lemma_index_path, lemma_index_exists, lemma_index_bytes) =
        if is_binary_cache {
            let idx = PathBuf::from(format!("{}.idx", path.display()));
            let lidx = PathBuf::from(format!("{}.lidx", path.display()));
            (
                Some(idx.display().to_string()),
                idx.is_file(),
                metadata_len(&idx),
                Some(lidx.display().to_string()),
                lidx.is_file(),
                metadata_len(&lidx),
            )
        } else {
            (None, false, None, None, false, None)
        };

    let recommendation = if production_ready {
        None
    } else if explicit_path {
        Some("Provide an existing --morph-lexicon path or install the OpenCorpora cache.")
    } else {
        Some(
            "Install morph-cache-v2 into data/lexicon/ or pass --morph-lexicon; otherwise Orthos uses the small bundled demo morphology.",
        )
    };
    let report = MorphStatusReport {
        backend,
        production_ready,
        path: path.display().to_string(),
        explicit_path,
        exists,
        bytes: metadata_len(&path),
        index_path,
        index_exists,
        index_bytes,
        lemma_index_path,
        lemma_index_exists,
        lemma_index_bytes,
        curated_project_supplement: include_curated_supplement,
        recommendation,
    };

    match format {
        Format::Json => println!("{}", serde_json::to_string_pretty(&report)?),
        Format::Human => print_morph_status_human(&report),
    }
    if require_production && !production_ready {
        anyhow::bail!(
            "production morphology is unavailable; Orthos would use the bundled demo fallback"
        );
    }
    Ok(())
}

fn metadata_len(path: &std::path::Path) -> Option<u64> {
    fs::metadata(path)
        .ok()
        .filter(|metadata| metadata.is_file())
        .map(|metadata| metadata.len())
}

fn print_morph_status_human(report: &MorphStatusReport) {
    println!("Morphology backend: {}", report.backend);
    println!(
        "Production ready: {}",
        if report.production_ready { "yes" } else { "no" }
    );
    println!("Source: {}", report.path);
    if let Some(bytes) = report.bytes {
        println!("Source size: {bytes} bytes");
    }
    if let Some(path) = &report.index_path {
        println!(
            "Form index: {} ({})",
            path,
            if report.index_exists {
                "present"
            } else {
                "missing; cache still usable with slower first lookup"
            }
        );
    }
    if let Some(path) = &report.lemma_index_path {
        println!(
            "Lemma index: {} ({})",
            path,
            if report.lemma_index_exists {
                "present"
            } else {
                "missing; lemma lookup may be slower"
            }
        );
    }
    println!(
        "Curated project supplement: {}",
        if report.curated_project_supplement {
            "enabled"
        } else {
            "disabled"
        }
    );
    if let Some(recommendation) = report.recommendation {
        println!("Recommendation: {recommendation}");
    }
}
