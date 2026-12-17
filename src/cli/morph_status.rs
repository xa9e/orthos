#[derive(Debug, serde::Serialize)]
struct MorphStatusReport {
    backend: &'static str,
    production_ready: bool,
    indexes_ready: bool,
    full_opencorpora: bool,
    path: String,
    discovery: &'static str,
    explicit_path: bool,
    exists: bool,
    bytes: Option<u64>,
    release_tag: Option<String>,
    index_path: Option<String>,
    index_exists: bool,
    index_current: bool,
    index_bytes: Option<u64>,
    lemma_index_path: Option<String>,
    lemma_index_exists: bool,
    lemma_index_current: bool,
    lemma_index_bytes: Option<u64>,
    curated_project_supplement: bool,
    recommendation: Option<&'static str>,
}

fn build_morph_status_report(
    morph_lexicon: Option<PathBuf>,
    include_curated_supplement: bool,
) -> MorphStatusReport {
    let explicit_path = morph_lexicon.is_some();
    let (path, discovery) = match morph_lexicon {
        Some(path) => (path, "explicit"),
        None => default_morph_cache_selection(),
    };
    let exists = path.is_file();
    let is_binary_cache = looks_like_binary_morph_cache(&path);
    let binary_cache_valid = !is_binary_cache || has_file_magic(&path, b"RLM2");
    let is_bundled_demo = is_bundled_demo_morph(&path);
    let production_ready = exists && binary_cache_valid && !is_bundled_demo;
    let backend = if !exists && !explicit_path {
        "missing-production-cache"
    } else if !exists {
        "missing-explicit-source"
    } else if is_bundled_demo {
        "demo-explicit"
    } else if is_binary_cache && !binary_cache_valid {
        "invalid-binary-cache"
    } else if is_binary_cache {
        "binary-cache"
    } else {
        "explicit-lexicon"
    };

    let (
        index_path,
        index_exists,
        index_current,
        index_bytes,
        lemma_index_path,
        lemma_index_exists,
        lemma_index_current,
        lemma_index_bytes,
    ) = if is_binary_cache {
        let idx = PathBuf::from(format!("{}.idx", path.display()));
        let lidx = PathBuf::from(format!("{}.lidx", path.display()));
        (
            Some(idx.display().to_string()),
            idx.is_file(),
            sidecar_matches_cache(&path, &idx, b"RLI3"),
            metadata_len(&idx),
            Some(lidx.display().to_string()),
            lidx.is_file(),
            sidecar_matches_cache(&path, &lidx, b"RLL1"),
            metadata_len(&lidx),
        )
    } else {
        (None, false, false, None, None, false, false, None)
    };

    let indexes_ready = is_binary_cache && index_current && lemma_index_current;
    // Valid RLM2/index headers alone do not distinguish a compiled demo
    // from the official morphology release. The indexed reader can inspect
    // the source and entry counts without reading the dictionary into RAM.
    let full_opencorpora = production_ready && indexes_ready
        && orthos::morph::IndexedMorphAnalyzer::open(&path, false, 0)
            .is_ok_and(|analyzer| orthos::MorphAnalyzer::has_large_opencorpora(&analyzer));
    let release_tag = if is_binary_cache && exists {
        read_morph_release_tag(&path)
    } else {
        None
    };
    let recommendation = if is_bundled_demo {
        Some(
            "The bundled demo morphology is intentionally small; run `orthos morph-install` for production coverage.",
        )
    } else if production_ready && is_binary_cache && !indexes_ready {
        Some(
            "Production morphology is available, but native indexes are missing or stale; run `orthos morph-install` to reinstall the verified cache set.",
        )
    } else if production_ready {
        None
    } else if exists && is_binary_cache {
        Some("The binary morphology cache has invalid format magic; run `orthos morph-install` or pass another --morph-lexicon.")
    } else if explicit_path {
        Some("Provide an existing --morph-lexicon path or run `orthos morph-install`.")
    } else {
        Some(
            "Run `orthos morph-install` to install the full dictionary; the demo is available only when selected explicitly for tests.",
        )
    };
    MorphStatusReport {
        backend,
        production_ready,
        indexes_ready,
        full_opencorpora,
        path: path.display().to_string(),
        discovery,
        explicit_path,
        exists,
        bytes: metadata_len(&path),
        release_tag,
        index_path,
        index_exists,
        index_current,
        index_bytes,
        lemma_index_path,
        lemma_index_exists,
        lemma_index_current,
        lemma_index_bytes,
        curated_project_supplement: include_curated_supplement,
        recommendation,
    }
}

fn morph_status_cmd(
    morph_lexicon: Option<PathBuf>,
    include_curated_supplement: bool,
    format: Format,
    require_production: bool,
    require_indexes: bool,
    require_release: Option<String>,
) -> Result<()> {
    let report = build_morph_status_report(morph_lexicon, include_curated_supplement);
    match format {
        Format::Json => outln!("{}", serde_json::to_string_pretty(&report)?),
        Format::Human => print_morph_status_human(&report),
    }
    require_morph_status(&report, require_production, require_indexes)?;
    require_morph_release(&report, require_release.as_deref())
}


fn is_bundled_demo_morph(path: &std::path::Path) -> bool {
    const DEMO_BYTES: &[u8] = include_bytes!("../../data/lexicon/demo_morph.tsv");

    if let Some(demo) = discover_project_resource(DEFAULT_DEMO_MORPH_PATH)
        && let (Ok(path), Ok(demo)) = (fs::canonicalize(path), fs::canonicalize(demo))
        && path == demo
    {
        return true;
    }
    if fs::metadata(path).ok().map(|metadata| metadata.len()) != Some(DEMO_BYTES.len() as u64) {
        return false;
    }
    fs::read(path).is_ok_and(|bytes| bytes == DEMO_BYTES)
}

fn looks_like_binary_morph_cache(path: &std::path::Path) -> bool {
    let extension_marks_cache = path
        .extension()
        .is_some_and(|ext| ext.to_string_lossy().eq_ignore_ascii_case("bincache"));
    extension_marks_cache || has_file_magic(path, b"RLM2") || has_file_magic(path, b"RLM1")
}

fn has_file_magic(path: &std::path::Path, expected: &[u8; 4]) -> bool {
    use std::io::Read;

    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic).is_ok() && &magic == expected
}

fn sidecar_matches_cache(
    cache_path: &std::path::Path,
    sidecar_path: &std::path::Path,
    expected_magic: &[u8; 4],
) -> bool {
    use std::io::Read;
    use std::time::UNIX_EPOCH;

    let Ok(cache_metadata) = fs::metadata(cache_path) else {
        return false;
    };
    let modified = cache_metadata
        .modified()
        .ok()
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok());
    let expected_len = cache_metadata.len();
    let expected_secs = modified.map_or(0, |value| value.as_secs());
    let expected_nanos = modified.map_or(0, |value| value.subsec_nanos());

    let Ok(mut file) = fs::File::open(sidecar_path) else {
        return false;
    };
    let mut header = [0u8; 28];
    if file.read_exact(&mut header).is_err() || &header[..4] != expected_magic {
        return false;
    }
    let len = u64::from_le_bytes(header[4..12].try_into().unwrap());
    let secs = u64::from_le_bytes(header[12..20].try_into().unwrap());
    let nanos = u32::from_le_bytes(header[20..24].try_into().unwrap());
    let buckets = u32::from_le_bytes(header[24..28].try_into().unwrap());
    len == expected_len && secs == expected_secs && nanos == expected_nanos && buckets == 65_536
}

fn read_morph_release_tag(path: &std::path::Path) -> Option<String> {
    let marker = PathBuf::from(format!("{}.version", path.display()));
    let value = fs::read_to_string(marker).ok()?;
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn metadata_len(path: &std::path::Path) -> Option<u64> {
    fs::metadata(path)
        .ok()
        .filter(|metadata| metadata.is_file())
        .map(|metadata| metadata.len())
}

fn print_morph_status_human(report: &MorphStatusReport) {
    outln!("Morphology backend: {}", report.backend);
    outln!(
        "Production ready: {}",
        if report.production_ready { "yes" } else { "no" }
    );
    outln!(
        "Indexes ready: {}",
        if report.indexes_ready { "yes" } else { "no" }
    );
    outln!("Discovery: {}", report.discovery);
    outln!("Source: {}", report.path);
    if let Some(release_tag) = report.release_tag.as_deref() {
        outln!("Release tag: {release_tag}");
    }
    if let Some(bytes) = report.bytes {
        outln!("Source size: {bytes} bytes");
    }
    if let Some(path) = &report.index_path {
        outln!(
            "Form index: {} ({})",
            path,
            if report.index_current {
                "present and current"
            } else if report.index_exists {
                "stale or invalid; cache still usable with slower lookup"
            } else {
                "missing; cache still usable with slower lookup"
            }
        );
    }
    if let Some(path) = &report.lemma_index_path {
        outln!(
            "Lemma index: {} ({})",
            path,
            if report.lemma_index_current {
                "present and current"
            } else if report.lemma_index_exists {
                "stale or invalid; lemma lookup may be slower"
            } else {
                "missing; lemma lookup may be slower"
            }
        );
    }
    outln!(
        "Curated project supplement: {}",
        if report.curated_project_supplement {
            "enabled"
        } else {
            "disabled"
        }
    );
    if let Some(recommendation) = report.recommendation {
        outln!("Recommendation: {recommendation}");
    }
}
