use std::io::{Seek, SeekFrom};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
struct CacheFileStamp {
    len: u64,
    modified_secs: u64,
    modified_nanos: u32,
}

#[derive(Debug, Clone, Eq, PartialEq)]
struct CacheIndexMatches {
    entry_offsets: Vec<u64>,
    metadata_offset: u64,
}

#[derive(Debug, Clone, Eq, PartialEq)]
struct CacheIndexEntry {
    key: String,
    hash: u64,
    cache_offset: u64,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
struct CacheIndexBucket {
    offset: u64,
    count: u32,
}

const CACHE_INDEX_BUCKETS: usize = 65_536;
const CACHE_INDEX_HEADER_BYTES: u64 = 40;
const CACHE_INDEX_BUCKET_BYTES: u64 = 12;

fn read_compact_cache_indexed(
    path: &Path,
    wanted_forms: &BTreeSet<String>,
) -> anyhow::Result<Option<MorphLexicon>> {
    let index_path = cache_index_path(path);
    if !index_path.exists() {
        return Ok(None);
    }
    let Some(matches) = read_cache_index_matches(path, &index_path, wanted_forms)? else {
        return Ok(None);
    };

    let mut file = std::io::BufReader::with_capacity(
        CACHE_RANDOM_IO_BUFFER_BYTES,
        fs::File::open(path).map_err(|e| anyhow::anyhow!("open cache {}: {}", path.display(), e))?,
    );
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic).map_err(|e| cache_err(path, e))?;
    validate_cache_magic(&magic, path)?;

    let mut entries: HashMap<String, Vec<MorphAnalysis>> =
        HashMap::with_capacity(matches.entry_offsets.len());
    let initial_offsets = matches.entry_offsets.into_iter().collect::<BTreeSet<_>>();
    read_cache_entries_at_offsets(&mut file, path, &initial_offsets, &mut entries)?;

    let wanted_lemmas = entries
        .values()
        .flatten()
        .filter(|analysis| analysis_supports_inflection_lookup(analysis))
        .map(|analysis| morph_lookup_key(&analysis.lemma))
        .collect::<BTreeSet<_>>();
    if !wanted_lemmas.is_empty() {
        let Some(lemma_offsets) = read_cache_lemma_index_matches(path, &wanted_lemmas)? else {
            return Ok(None);
        };
        let additional_offsets = lemma_offsets
            .into_iter()
            .filter(|offset| !initial_offsets.contains(offset))
            .collect::<BTreeSet<_>>();
        read_cache_entries_at_offsets(&mut file, path, &additional_offsets, &mut entries)?;
    }

    file.seek(SeekFrom::Start(matches.metadata_offset))
        .map_err(|e| cache_err(path, e))?;
    let mut metadata = read_cache_metadata(&mut file, path)?;
    let loaded_entries = entries.values().map(Vec::len).sum();
    for item in &mut metadata {
        item.entry_count = Some(loaded_entries);
    }
    let capabilities = AnalyzerCapabilities::project_lexicon(&metadata);
    Ok(Some(MorphLexicon::from_parts(
        entries,
        metadata,
        capabilities,
    )))
}

fn read_cache_entries_at_offsets(
    file: &mut (impl Read + Seek),
    path: &Path,
    offsets: &BTreeSet<u64>,
    entries: &mut HashMap<String, Vec<MorphAnalysis>>,
) -> anyhow::Result<()> {
    for offset in offsets {
        file.seek(SeekFrom::Start(*offset))
            .map_err(|e| cache_err(path, e))?;
        let raw_key = read_str(file, path)?;
        let key = morph_lookup_key(&raw_key);
        let analysis_count = read_u32(file, path)? as usize;
        let analyses = read_analysis_records(file, analysis_count, path)?;
        entries.entry(key).or_default().extend(analyses);
    }
    Ok(())
}

fn analysis_supports_inflection_lookup(analysis: &MorphAnalysis) -> bool {
    matches!(
        analysis.pos,
        PartOfSpeech::Noun
            | PartOfSpeech::Adjective
            | PartOfSpeech::Verb
            | PartOfSpeech::Participle
            | PartOfSpeech::Pronoun
            | PartOfSpeech::Numeral
    )
}

fn read_cache_index_matches(
    cache_path: &Path,
    index_path: &Path,
    wanted_forms: &BTreeSet<String>,
) -> anyhow::Result<Option<CacheIndexMatches>> {
    let expected_stamp = cache_file_stamp(cache_path)?;
    let mut file = std::io::BufReader::with_capacity(
        CACHE_RANDOM_IO_BUFFER_BYTES,
        fs::File::open(index_path)
            .map_err(|e| anyhow::anyhow!("open cache index {}: {}", index_path.display(), e))?,
    );
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)
        .map_err(|e| cache_err(index_path, e))?;
    if &magic != CACHE_INDEX_MAGIC {
        return Ok(None);
    }
    let actual_stamp = CacheFileStamp {
        len: read_u64(&mut file, index_path)?,
        modified_secs: read_u64(&mut file, index_path)?,
        modified_nanos: read_u32(&mut file, index_path)?,
    };
    if actual_stamp != expected_stamp {
        return Ok(None);
    }

    let bucket_count = read_u32(&mut file, index_path)? as usize;
    let _entry_count = read_u32(&mut file, index_path)? as usize;
    let metadata_offset = read_u64(&mut file, index_path)?;
    if bucket_count != CACHE_INDEX_BUCKETS {
        return Ok(None);
    }

    let mut wanted_by_bucket = std::collections::BTreeMap::<usize, Vec<(&str, u64)>>::new();
    for form in wanted_forms {
        let hash = stable_cache_key_hash(form);
        wanted_by_bucket
            .entry(bucket_for_hash(hash, bucket_count))
            .or_default()
            .push((form.as_str(), hash));
    }

    let mut entry_offsets = Vec::with_capacity(wanted_forms.len());
    for (bucket_id, wanted) in wanted_by_bucket {
        let bucket = read_cache_index_bucket(
            &mut file,
            index_path,
            CACHE_INDEX_HEADER_BYTES,
            bucket_id,
        )?;
        if bucket.count == 0 {
            continue;
        }
        file.seek(SeekFrom::Start(bucket.offset))
            .map_err(|e| cache_err(index_path, e))?;
        for _ in 0..bucket.count {
            let hash = read_u64(&mut file, index_path)?;
            let cache_offset = read_u64(&mut file, index_path)?;
            let key = read_str(&mut file, index_path)?;
            if wanted
                .iter()
                .any(|(wanted_key, wanted_hash)| *wanted_hash == hash && *wanted_key == key)
            {
                entry_offsets.push(cache_offset);
            }
        }
    }
    Ok(Some(CacheIndexMatches {
        entry_offsets,
        metadata_offset,
    }))
}

fn read_cache_index_bucket(
    file: &mut (impl Read + Seek),
    index_path: &Path,
    header_bytes: u64,
    bucket_id: usize,
) -> anyhow::Result<CacheIndexBucket> {
    let bucket_offset = header_bytes
        .checked_add((bucket_id as u64).saturating_mul(CACHE_INDEX_BUCKET_BYTES))
        .ok_or_else(|| anyhow::anyhow!("cache index bucket offset overflow"))?;
    file.seek(SeekFrom::Start(bucket_offset))
        .map_err(|error| cache_err(index_path, error))?;
    Ok(CacheIndexBucket {
        offset: read_u64(file, index_path)?,
        count: read_u32(file, index_path)?,
    })
}

fn bucket_for_hash(hash: u64, bucket_count: usize) -> usize {
    hash as usize & (bucket_count - 1)
}

fn stable_cache_key_hash(value: &str) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in value.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn cache_index_path(path: &Path) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(".idx");
    PathBuf::from(value)
}

fn cache_file_stamp(path: &Path) -> anyhow::Result<CacheFileStamp> {
    let metadata = fs::metadata(path)
        .map_err(|e| anyhow::anyhow!("stat cache {}: {}", path.display(), e))?;
    Ok(cache_stamp_from_metadata(&metadata))
}

fn cache_stamp_from_metadata(metadata: &fs::Metadata) -> CacheFileStamp {
    let modified = metadata
        .modified()
        .ok()
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok());
    CacheFileStamp {
        len: metadata.len(),
        modified_secs: modified.map_or(0, |value| value.as_secs()),
        modified_nanos: modified.map_or(0, |value| value.subsec_nanos()),
    }
}
