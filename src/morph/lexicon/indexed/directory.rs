//! The bucket table is small (~0.75 MiB on disk per sidecar). Keep it
//! resident and issue one read per non-empty bucket. Compare the full key
//! even on a hash match, without allocating strings for unrelated keys.
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum IndexKind {
    Form,
    Lemma,
}

#[derive(Debug)]
pub(super) struct Directory {
    kind: IndexKind,
    path: PathBuf,
    file: fs::File,
    buckets: Vec<CacheIndexBucket>,
    buffer: Vec<u8>,
    pub(super) records: u32,
    pub(super) metadata_offset: u64,
}

impl Directory {
    pub(super) fn open(
        path: PathBuf,
        kind: IndexKind,
        stamp: CacheFileStamp,
    ) -> anyhow::Result<Self> {
        let (expected_magic, header_size, bucket_count, bucket_size) = match kind {
            IndexKind::Form => (
                CACHE_INDEX_MAGIC,
                CACHE_INDEX_HEADER_BYTES,
                CACHE_INDEX_BUCKETS,
                CACHE_INDEX_BUCKET_BYTES,
            ),
            IndexKind::Lemma => (
                CACHE_LEMMA_INDEX_MAGIC,
                CACHE_LEMMA_INDEX_HEADER_BYTES,
                CACHE_LEMMA_INDEX_BUCKETS,
                CACHE_LEMMA_INDEX_BUCKET_BYTES,
            ),
        };
        let file = fs::File::open(&path)
            .with_context(|| format!("open morphology index {}", path.display()))?;
        let len = file.metadata()?.len();
        let mut reader = io::BufReader::new(file);
        let mut magic = [0u8; 4];
        reader
            .read_exact(&mut magic)
            .map_err(|e| cache_err(&path, e))?;
        let actual = CacheFileStamp {
            len: read_u64(&mut reader, &path)?,
            modified_secs: read_u64(&mut reader, &path)?,
            modified_nanos: read_u32(&mut reader, &path)?,
        };
        ensure!(
            &magic == expected_magic
                && actual == stamp
                && read_u32(&mut reader, &path)? as usize == bucket_count,
            "invalid or stale morphology index {}",
            path.display()
        );
        let records = read_u32(&mut reader, &path)?;
        let metadata_offset = if kind == IndexKind::Form {
            read_u64(&mut reader, &path)?
        } else {
            0
        };
        let mut buckets = Vec::with_capacity(bucket_count + 1);
        let mut total = 0u64;
        for _ in 0..bucket_count {
            let offset = read_u64(&mut reader, &path)?;
            let count = read_u32(&mut reader, &path)?;
            total += u64::from(count);
            buckets.push(CacheIndexBucket { offset, count });
        }
        // Sentinel lets us compute the last bucket's exact byte length too.
        buckets.push(CacheIndexBucket {
            offset: len,
            count: 0,
        });
        ensure!(
            total == u64::from(records)
                && buckets[0].offset == header_size + bucket_size * bucket_count as u64
                && buckets.windows(2).all(|pair| {
                    let [a, b] = [pair[0], pair[1]];
                    b.offset.checked_sub(a.offset).is_some_and(|bytes| {
                        (bytes == 0) == (a.count == 0)
                            && bytes >= 16 * u64::from(a.count)
                            && bytes <= 16 * 1024 * 1024
                    })
                }),
            "invalid morphology bucket directory {}",
            path.display()
        );
        Ok(Self {
            kind,
            path,
            file: reader.into_inner(),
            buckets,
            buffer: Vec::new(),
            records,
            metadata_offset,
        })
    }

    pub(super) fn offsets(&mut self, key: &str) -> anyhow::Result<Vec<u64>> {
        let hash = stable_cache_key_hash(key);
        let index = bucket_for_hash(hash, self.buckets.len() - 1);
        let bucket = self.buckets[index];
        if bucket.count == 0 {
            return Ok(Vec::new());
        }
        let size = (self.buckets[index + 1].offset - bucket.offset) as usize;
        self.buffer.resize(size, 0);
        let path = &self.path;
        self.file
            .seek(SeekFrom::Start(bucket.offset))
            .map_err(|e| cache_err(path, e))?;
        self.file
            .read_exact(&mut self.buffer)
            .map_err(|e| cache_err(path, e))?;
        let mut bytes = self.buffer.as_slice();
        let mut offsets = Vec::new();
        for _ in 0..bucket.count {
            let record_hash = read_u64(&mut bytes, path)?;
            let form_offset = match self.kind {
                IndexKind::Form => Some(read_u64(&mut bytes, path)?),
                IndexKind::Lemma => None,
            };
            let length = read_u32(&mut bytes, path)? as usize;
            let (stored, rest) = bytes
                .split_at_checked(length)
                .with_context(|| format!("invalid indexed key length in {}", path.display()))?;
            bytes = rest;
            let matches = record_hash == hash && stored == key.as_bytes();
            if let Some(offset) = form_offset {
                if matches {
                    offsets.push(offset);
                }
            } else {
                let count = read_u32(&mut bytes, path)? as usize;
                ensure!(
                    count <= bytes.len() / 8,
                    "invalid morphology offset list in {}",
                    path.display()
                );
                if matches {
                    ensure!(
                        count <= MAX_LEMMA_ENTRY_OFFSETS,
                        "oversized morphology paradigm in {}",
                        path.display()
                    );
                    for _ in 0..count {
                        offsets.push(read_u64(&mut bytes, path)?);
                    }
                } else {
                    bytes = &bytes[count * 8..];
                }
            }
        }
        ensure!(
            bytes.is_empty(),
            "trailing bytes in morphology bucket {}",
            path.display()
        );
        Ok(offsets)
    }
}
