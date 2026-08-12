fn ensure_compact_cache_index(path: &Path) -> anyhow::Result<()> {
    let index_path = cache_index_path(path);
    let stamp = cache_file_stamp(path)?;
    if upgrade_legacy_cache_index(path, &index_path, stamp)? {
        return Ok(());
    }
    let mut file = std::io::BufReader::with_capacity(
        CACHE_IO_BUFFER_BYTES,
        fs::File::open(path).map_err(|e| anyhow::anyhow!("open cache {}: {}", path.display(), e))?,
    );
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic).map_err(|e| cache_err(path, e))?;
    validate_cache_magic(&magic, path)?;

    let entry_count = read_u32(&mut file, path)? as usize;
    let mut entries = Vec::with_capacity(entry_count);
    for _ in 0..entry_count {
        let entry_offset = file.stream_position().map_err(|e| cache_err(path, e))?;
        let raw_key = read_str(&mut file, path)?;
        let key = morph_lookup_key(&raw_key);
        let analysis_count = read_u32(&mut file, path)? as usize;
        skip_analysis_records(&mut file, analysis_count, path)?;
        entries.push(CacheIndexEntry {
            hash: stable_cache_key_hash(&key),
            key,
            cache_offset: entry_offset,
        });
    }
    let metadata_offset = file.stream_position().map_err(|e| cache_err(path, e))?;
    let _ = read_cache_metadata(&mut file, path)?;

    let mut writer = std::io::BufWriter::with_capacity(
        CACHE_IO_BUFFER_BYTES,
        fs::File::create(&index_path)
            .map_err(|e| anyhow::anyhow!("create cache index {}: {}", index_path.display(), e))?,
    );
    write_cache_index(&mut writer, &index_path, stamp, entries, metadata_offset)
}

fn upgrade_legacy_cache_index(
    cache_path: &Path,
    index_path: &Path,
    current_stamp: CacheFileStamp,
) -> anyhow::Result<bool> {
    if !index_path.exists() {
        return Ok(false);
    }

    let mut file = std::io::BufReader::with_capacity(
        CACHE_IO_BUFFER_BYTES,
        fs::File::open(index_path)
            .map_err(|e| anyhow::anyhow!("open cache index {}: {}", index_path.display(), e))?,
    );
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)
        .map_err(|e| cache_err(index_path, e))?;
    if &magic != LEGACY_CACHE_INDEX_MAGIC {
        return Ok(false);
    }

    let legacy_stamp = CacheFileStamp {
        len: read_u64(&mut file, index_path)?,
        modified_secs: read_u64(&mut file, index_path)?,
        modified_nanos: read_u32(&mut file, index_path)?,
    };
    if legacy_stamp.len != current_stamp.len {
        return Ok(false);
    }

    let bucket_count = read_u32(&mut file, index_path)? as usize;
    let entry_count = read_u32(&mut file, index_path)? as usize;
    let metadata_offset = read_u64(&mut file, index_path)?;
    if bucket_count != CACHE_INDEX_BUCKETS {
        return Ok(false);
    }

    let mut buckets = Vec::with_capacity(bucket_count);
    for _ in 0..bucket_count {
        buckets.push(CacheIndexBucket {
            offset: read_u64(&mut file, index_path)?,
            count: read_u32(&mut file, index_path)?,
        });
    }

    let sample_stride = (entry_count / 64).max(1);
    let mut samples = Vec::with_capacity(64);
    let mut entries = Vec::with_capacity(entry_count);
    let mut seen = 0usize;
    // Bucket payloads are serialized contiguously in bucket order. Reading
    // them as one stream avoids tens of thousands of seek syscalls while
    // upgrading the 3M-entry release index.
    for bucket in buckets {
        for _ in 0..bucket.count {
            let _legacy_hash = read_u64(&mut file, index_path)?;
            let cache_offset = read_u64(&mut file, index_path)?;
            let raw_key = read_str(&mut file, index_path)?;
            if seen.is_multiple_of(sample_stride) && samples.len() < 64 {
                samples.push((cache_offset, raw_key.clone()));
            }
            let key = morph_lookup_key(&raw_key);
            entries.push(CacheIndexEntry {
                hash: stable_cache_key_hash(&key),
                key,
                cache_offset,
            });
            seen += 1;
        }
    }
    if seen != entry_count
        || !legacy_index_matches_cache(cache_path, entry_count, metadata_offset, &samples)?
    {
        return Ok(false);
    }

    let temp_path = temporary_cache_index_path(index_path);
    let write_result = (|| -> anyhow::Result<()> {
        let mut writer = std::io::BufWriter::with_capacity(
            CACHE_IO_BUFFER_BYTES,
            fs::File::create(&temp_path).map_err(|e| {
                anyhow::anyhow!("create cache index {}: {}", temp_path.display(), e)
            })?,
        );
        write_cache_index(
            &mut writer,
            &temp_path,
            current_stamp,
            entries,
            metadata_offset,
        )?;
        writer.flush().map_err(|e| cache_err(&temp_path, e))?;
        fs::rename(&temp_path, index_path).map_err(|e| {
            anyhow::anyhow!(
                "replace cache index {} with upgraded index: {}",
                index_path.display(),
                e
            )
        })?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    write_result?;
    Ok(true)
}

fn legacy_index_matches_cache(
    cache_path: &Path,
    expected_entry_count: usize,
    metadata_offset: u64,
    samples: &[(u64, String)],
) -> anyhow::Result<bool> {
    let mut file = std::io::BufReader::with_capacity(
        CACHE_IO_BUFFER_BYTES,
        fs::File::open(cache_path)
            .map_err(|e| anyhow::anyhow!("open cache {}: {}", cache_path.display(), e))?,
    );
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)
        .map_err(|e| cache_err(cache_path, e))?;
    validate_cache_magic(&magic, cache_path)?;
    if read_u32(&mut file, cache_path)? as usize != expected_entry_count {
        return Ok(false);
    }
    for (offset, expected_key) in samples {
        file.seek(SeekFrom::Start(*offset))
            .map_err(|e| cache_err(cache_path, e))?;
        if read_str(&mut file, cache_path)? != *expected_key {
            return Ok(false);
        }
    }
    file.seek(SeekFrom::Start(metadata_offset))
        .map_err(|e| cache_err(cache_path, e))?;
    Ok(read_cache_metadata(&mut file, cache_path).is_ok())
}

fn temporary_cache_index_path(index_path: &Path) -> PathBuf {
    let mut value = index_path.as_os_str().to_os_string();
    value.push(".tmp");
    PathBuf::from(value)
}

fn write_cache_index<W: Write>(
    writer: &mut W,
    index_path: &Path,
    stamp: CacheFileStamp,
    entries: Vec<CacheIndexEntry>,
    metadata_offset: u64,
) -> anyhow::Result<()> {
    let buckets = cache_index_buckets(entries);
    let mut bucket_offsets = Vec::with_capacity(buckets.len());
    let mut next_offset =
        CACHE_INDEX_HEADER_BYTES + CACHE_INDEX_BUCKET_BYTES * buckets.len() as u64;
    for bucket in &buckets {
        bucket_offsets.push(CacheIndexBucket {
            offset: next_offset,
            count: bucket.len() as u32,
        });
        next_offset += bucket
            .iter()
            .map(|entry| 8 + 8 + 4 + entry.key.len() as u64)
            .sum::<u64>();
    }

    writer
        .write_all(CACHE_INDEX_MAGIC)
        .map_err(|e| cache_err(index_path, e))?;
    write_u64(writer, stamp.len, index_path)?;
    write_u64(writer, stamp.modified_secs, index_path)?;
    write_u32(writer, stamp.modified_nanos, index_path)?;
    write_u32(writer, buckets.len() as u32, index_path)?;
    write_u32(
        writer,
        buckets.iter().map(Vec::len).sum::<usize>() as u32,
        index_path,
    )?;
    write_u64(writer, metadata_offset, index_path)?;
    for bucket in &bucket_offsets {
        write_u64(writer, bucket.offset, index_path)?;
        write_u32(writer, bucket.count, index_path)?;
    }
    for bucket in &buckets {
        for entry in bucket {
            write_u64(writer, entry.hash, index_path)?;
            write_u64(writer, entry.cache_offset, index_path)?;
            write_str(writer, &entry.key, index_path)?;
        }
    }
    Ok(())
}

fn cache_index_buckets(entries: Vec<CacheIndexEntry>) -> Vec<Vec<CacheIndexEntry>> {
    let mut buckets = (0..CACHE_INDEX_BUCKETS)
        .map(|_| Vec::new())
        .collect::<Vec<_>>();
    for entry in entries {
        buckets[bucket_for_hash(entry.hash, CACHE_INDEX_BUCKETS)].push(entry);
    }
    for bucket in &mut buckets {
        bucket.sort_by(|left, right| left.hash.cmp(&right.hash).then_with(|| left.key.cmp(&right.key)));
    }
    buckets
}
