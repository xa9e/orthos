const CACHE_LEMMA_INDEX_BUCKETS: usize = 65_536;
const CACHE_LEMMA_INDEX_HEADER_BYTES: u64 = 32;
const CACHE_LEMMA_INDEX_BUCKET_BYTES: u64 = 12;
const MAX_LEMMA_ENTRY_OFFSETS: usize = 2_048;

#[derive(Debug, Clone, Eq, PartialEq)]
struct CacheLemmaIndexRecord {
    key: String,
    hash: u64,
    entry_offsets: Vec<u64>,
}

fn cache_lemma_index_is_current(
    index_path: &Path,
    expected_stamp: CacheFileStamp,
) -> anyhow::Result<bool> {
    if !index_path.exists() {
        return Ok(false);
    }
    let mut file = std::io::BufReader::with_capacity(
        CACHE_IO_BUFFER_BYTES,
        fs::File::open(index_path)
            .map_err(|e| anyhow::anyhow!("open cache lemma index {}: {}", index_path.display(), e))?,
    );
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)
        .map_err(|e| cache_err(index_path, e))?;
    if &magic != CACHE_LEMMA_INDEX_MAGIC {
        return Ok(false);
    }
    let stamp = CacheFileStamp {
        len: read_u64(&mut file, index_path)?,
        modified_secs: read_u64(&mut file, index_path)?,
        modified_nanos: read_u32(&mut file, index_path)?,
    };
    if stamp != expected_stamp {
        return Ok(false);
    }
    let bucket_count = read_u32(&mut file, index_path)? as usize;
    let _record_count = read_u32(&mut file, index_path)? as usize;
    Ok(bucket_count == CACHE_LEMMA_INDEX_BUCKETS)
}

fn read_cache_lemma_index_matches(
    cache_path: &Path,
    wanted_lemmas: &BTreeSet<String>,
) -> anyhow::Result<Option<Vec<u64>>> {
    let index_path = cache_lemma_index_path(cache_path);
    if !index_path.exists() {
        return Ok(None);
    }
    let expected_stamp = cache_file_stamp(cache_path)?;
    let mut file = std::io::BufReader::with_capacity(
        CACHE_IO_BUFFER_BYTES,
        fs::File::open(&index_path).map_err(|e| {
            anyhow::anyhow!("open cache lemma index {}: {}", index_path.display(), e)
        })?,
    );
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)
        .map_err(|e| cache_err(&index_path, e))?;
    if &magic != CACHE_LEMMA_INDEX_MAGIC {
        return Ok(None);
    }
    let actual_stamp = CacheFileStamp {
        len: read_u64(&mut file, &index_path)?,
        modified_secs: read_u64(&mut file, &index_path)?,
        modified_nanos: read_u32(&mut file, &index_path)?,
    };
    if actual_stamp != expected_stamp {
        return Ok(None);
    }
    let bucket_count = read_u32(&mut file, &index_path)? as usize;
    let _record_count = read_u32(&mut file, &index_path)? as usize;
    if bucket_count != CACHE_LEMMA_INDEX_BUCKETS {
        return Ok(None);
    }

    let mut buckets = Vec::with_capacity(bucket_count);
    for _ in 0..bucket_count {
        buckets.push(CacheIndexBucket {
            offset: read_u64(&mut file, &index_path)?,
            count: read_u32(&mut file, &index_path)?,
        });
    }
    let mut wanted_by_bucket = HashMap::<usize, Vec<(String, u64)>>::new();
    for lemma in wanted_lemmas {
        let key = morph_lookup_key(lemma);
        let hash = stable_cache_key_hash(&key);
        wanted_by_bucket
            .entry(bucket_for_hash(hash, bucket_count))
            .or_default()
            .push((key, hash));
    }

    let mut offsets = BTreeSet::new();
    for (bucket_id, wanted) in wanted_by_bucket {
        let Some(bucket) = buckets.get(bucket_id).copied() else {
            continue;
        };
        if bucket.count == 0 {
            continue;
        }
        file.seek(SeekFrom::Start(bucket.offset))
            .map_err(|e| cache_err(&index_path, e))?;
        for _ in 0..bucket.count {
            let hash = read_u64(&mut file, &index_path)?;
            let key = read_str(&mut file, &index_path)?;
            let offset_count = read_u32(&mut file, &index_path)? as usize;
            let matched = wanted
                .iter()
                .any(|(wanted_key, wanted_hash)| *wanted_hash == hash && *wanted_key == key);
            if matched && offset_count <= MAX_LEMMA_ENTRY_OFFSETS {
                for _ in 0..offset_count {
                    offsets.insert(read_u64(&mut file, &index_path)?);
                }
            } else {
                skip_u64_values(&mut file, offset_count, &index_path)?;
            }
        }
    }
    Ok(Some(offsets.into_iter().collect()))
}

fn skip_u64_values<R: Read>(
    reader: &mut R,
    count: usize,
    path_for_err: &Path,
) -> anyhow::Result<()> {
    let mut remaining = count;
    let mut buffer = [0u8; 8 * 256];
    while remaining > 0 {
        let chunk = remaining.min(256);
        reader
            .read_exact(&mut buffer[..chunk * 8])
            .map_err(|e| cache_err(path_for_err, e))?;
        remaining -= chunk;
    }
    Ok(())
}

fn cache_lemma_index_path(path: &Path) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(".lidx");
    PathBuf::from(value)
}
