fn ensure_compact_cache_indexes(path: &Path) -> anyhow::Result<()> {
    ensure_compact_cache_index(path)?;
    ensure_compact_cache_lemma_index(path)
}

fn ensure_compact_cache_lemma_index(path: &Path) -> anyhow::Result<()> {
    let index_path = cache_lemma_index_path(path);
    let stamp = cache_file_stamp(path)?;
    if cache_lemma_index_is_current(&index_path, stamp)? {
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
    let mut offsets_by_lemma = HashMap::<String, Vec<u64>>::new();
    for _ in 0..entry_count {
        let entry_offset = file.stream_position().map_err(|e| cache_err(path, e))?;
        skip_str(&mut file, path)?;
        let analysis_count = read_u32(&mut file, path)? as usize;
        for lemma in read_analysis_lemma_keys(&mut file, analysis_count, path)? {
            offsets_by_lemma.entry(lemma).or_default().push(entry_offset);
        }
    }
    let metadata_offset = file.stream_position().map_err(|e| cache_err(path, e))?;
    let _ = read_cache_metadata(&mut file, path)?;

    let records = offsets_by_lemma
        .into_iter()
        .map(|(key, entry_offsets)| CacheLemmaIndexRecord {
            hash: stable_cache_key_hash(&key),
            key,
            entry_offsets,
        })
        .collect::<Vec<_>>();
    let temp_path = temporary_cache_lemma_index_path(&index_path);
    let write_result = (|| -> anyhow::Result<()> {
        let mut writer = std::io::BufWriter::with_capacity(
            CACHE_IO_BUFFER_BYTES,
            fs::File::create(&temp_path).map_err(|e| {
                anyhow::anyhow!("create cache lemma index {}: {}", temp_path.display(), e)
            })?,
        );
        write_cache_lemma_index(&mut writer, &temp_path, stamp, records)?;
        writer.flush().map_err(|e| cache_err(&temp_path, e))?;
        fs::rename(&temp_path, &index_path).map_err(|e| {
            anyhow::anyhow!(
                "replace cache lemma index {}: {}",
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

    // Keep this sanity check close to the builder: an offset bug would make
    // replacement generation silently use unrelated paradigms.
    let mut metadata_file = std::io::BufReader::new(
        fs::File::open(path).map_err(|e| anyhow::anyhow!("open cache {}: {}", path.display(), e))?,
    );
    metadata_file
        .seek(SeekFrom::Start(metadata_offset))
        .map_err(|e| cache_err(path, e))?;
    let _ = read_cache_metadata(&mut metadata_file, path)?;
    Ok(())
}

fn read_analysis_lemma_keys<R: Read>(
    reader: &mut R,
    count: usize,
    path_for_err: &Path,
) -> anyhow::Result<BTreeSet<String>> {
    let mut lemmas = BTreeSet::new();
    for _ in 0..count {
        skip_str(reader, path_for_err)?;
        let lemma = read_str(reader, path_for_err)?;
        let _ = read_u8(reader, path_for_err)?;
        skip_str(reader, path_for_err)?;
        skip_opt_str(reader, path_for_err)?;
        skip_opt_str(reader, path_for_err)?;
        skip_opt_str(reader, path_for_err)?;
        lemmas.insert(morph_lookup_key(&lemma));
    }
    Ok(lemmas)
}

fn write_cache_lemma_index<W: Write>(
    writer: &mut W,
    index_path: &Path,
    stamp: CacheFileStamp,
    records: Vec<CacheLemmaIndexRecord>,
) -> anyhow::Result<()> {
    let buckets = cache_lemma_index_buckets(records);
    let mut bucket_offsets = Vec::with_capacity(buckets.len());
    let mut next_offset = CACHE_LEMMA_INDEX_HEADER_BYTES
        + CACHE_LEMMA_INDEX_BUCKET_BYTES * buckets.len() as u64;
    for bucket in &buckets {
        bucket_offsets.push(CacheIndexBucket {
            offset: next_offset,
            count: bucket.len() as u32,
        });
        next_offset += bucket
            .iter()
            .map(|record| 8 + 4 + record.key.len() as u64 + 4 + 8 * record.entry_offsets.len() as u64)
            .sum::<u64>();
    }

    writer
        .write_all(CACHE_LEMMA_INDEX_MAGIC)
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
    for bucket in &bucket_offsets {
        write_u64(writer, bucket.offset, index_path)?;
        write_u32(writer, bucket.count, index_path)?;
    }
    for bucket in &buckets {
        for record in bucket {
            write_u64(writer, record.hash, index_path)?;
            write_str(writer, &record.key, index_path)?;
            write_u32(writer, record.entry_offsets.len() as u32, index_path)?;
            for offset in &record.entry_offsets {
                write_u64(writer, *offset, index_path)?;
            }
        }
    }
    Ok(())
}

fn cache_lemma_index_buckets(
    records: Vec<CacheLemmaIndexRecord>,
) -> Vec<Vec<CacheLemmaIndexRecord>> {
    let mut buckets = (0..CACHE_LEMMA_INDEX_BUCKETS)
        .map(|_| Vec::new())
        .collect::<Vec<_>>();
    for record in records {
        buckets[bucket_for_hash(record.hash, CACHE_LEMMA_INDEX_BUCKETS)].push(record);
    }
    for bucket in &mut buckets {
        bucket.sort_by(|left, right| left.hash.cmp(&right.hash).then_with(|| left.key.cmp(&right.key)));
    }
    buckets
}

fn temporary_cache_lemma_index_path(index_path: &Path) -> PathBuf {
    let mut value = index_path.as_os_str().to_os_string();
    value.push(".tmp");
    PathBuf::from(value)
}
