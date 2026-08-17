const MORPH_RELEASE_BASE: &str = "https://github.com/xa9e/orthos/releases/download";
const MORPH_DOWNLOAD_CACHE_ENV: &str = "ORTHOS_MORPH_DOWNLOAD_CACHE";
const MORPH_BASE_URL_ENV: &str = "ORTHOS_MORPH_CACHE_BASE_URL";
const MORPH_BUCKET_COUNT: u32 = 65_536;

#[derive(Clone, Copy)]
struct MorphReleaseAsset {
    archive: &'static str,
    installed: &'static str,
    magic: [u8; 4],
}

const MORPH_RELEASE_ASSETS: [MorphReleaseAsset; 3] = [
    MorphReleaseAsset {
        archive: "opencorpora.rlm2.bincache.zst",
        installed: "opencorpora.bincache",
        magic: *b"RLM2",
    },
    MorphReleaseAsset {
        archive: "opencorpora.rli3.idx.zst",
        installed: "opencorpora.bincache.idx",
        magic: *b"RLI3",
    },
    MorphReleaseAsset {
        archive: "opencorpora.rll1.lidx.zst",
        installed: "opencorpora.bincache.lidx",
        magic: *b"RLL1",
    },
];
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NativeIndexHeader {
    cache_bytes: u64,
    modified_secs: u64,
    modified_nanos: u32,
    bucket_count: u32,
}

fn install_native_morph_release(
    destination: &std::path::Path,
    download_cache: &std::path::Path,
    base_url: &str,
    version: &str,
    offline: bool,
) -> Result<PathBuf> {
    validate_morph_release_tag(version)?;
    std::fs::create_dir_all(destination)
        .with_context(|| format!("failed to create {}", destination.display()))?;
    std::fs::create_dir_all(download_cache)
        .with_context(|| format!("failed to create {}", download_cache.display()))?;

    let sums_path = download_cache.join("SHA256SUMS");
    if offline {
        if !sums_path.is_file() {
            anyhow::bail!(
                "offline morphology install requires cached checksums at {}",
                sums_path.display()
            );
        }
    } else {
        fetch_url(&release_url(base_url, "SHA256SUMS"), &sums_path)?;
    }
    let sums = std::fs::read_to_string(&sums_path)
        .with_context(|| format!("failed to read {}", sums_path.display()))?;

    for asset in MORPH_RELEASE_ASSETS {
        let expected = checksum_for_asset(&sums, asset.archive)?;
        let cached = download_cache.join(asset.archive);
        if cached.is_file() && sha256_file(&cached)? == expected {
            eprintln!("using verified cached {}", asset.archive);
            continue;
        }
        if offline {
            anyhow::bail!(
                "offline morphology install requires a verified cached asset: {}",
                cached.display()
            );
        }
        download_verified_asset(base_url, asset.archive, &expected, &cached)?;
    }

    let stage = unique_child(destination, ".opencorpora-install");
    std::fs::create_dir(&stage)
        .with_context(|| format!("failed to create staging directory {}", stage.display()))?;
    let result = stage_and_activate(destination, download_cache, &stage, version);
    let _ = std::fs::remove_dir_all(&stage);
    result
}

fn stage_and_activate(
    destination: &std::path::Path,
    download_cache: &std::path::Path,
    stage: &std::path::Path,
    version: &str,
) -> Result<PathBuf> {
    eprintln!("decompressing and validating OpenCorpora morphology cache");
    for asset in MORPH_RELEASE_ASSETS {
        let source = download_cache.join(asset.archive);
        let target = stage.join(asset.installed);
        decompress_zstd(&source, &target)?;
        require_magic(&target, &asset.magic)?;
    }

    let primary = stage.join("opencorpora.bincache");
    let form_index = stage.join("opencorpora.bincache.idx");
    let lemma_index = stage.join("opencorpora.bincache.lidx");
    let primary_bytes = std::fs::metadata(&primary)?.len();
    let form = validate_native_index_structure(&form_index, b"RLI3", primary_bytes)?;
    let lemma = validate_native_index_structure(&lemma_index, b"RLL1", primary_bytes)?;
    let expected = NativeIndexHeader {
        cache_bytes: primary_bytes,
        ..form
    };
    if form != expected || lemma != expected || expected.bucket_count != MORPH_BUCKET_COUNT {
        anyhow::bail!("morphology cache/index headers do not describe the same RLM2 source");
    }
    if expected.modified_nanos >= 1_000_000_000 {
        anyhow::bail!("invalid nanosecond timestamp in morphology index header");
    }
    filetime::set_file_mtime(
        &primary,
        filetime::FileTime::from_unix_time(
            expected.modified_secs.try_into().context("cache timestamp is too large")?,
            expected.modified_nanos,
        ),
    )
    .with_context(|| format!("failed to restore cache timestamp for {}", primary.display()))?;

    let version_marker = stage.join("opencorpora.bincache.version");
    std::fs::write(&version_marker, format!("{version}\n"))?;

    // Indexes may safely arrive before the matching cache: their embedded stamp
    // makes them stale for an older cache. The primary cache is the commit point;
    // the release marker is last so an interrupted install is retried next time.
    for name in [
        "opencorpora.bincache.idx",
        "opencorpora.bincache.lidx",
        "opencorpora.bincache",
        "opencorpora.bincache.version",
    ] {
        replace_file(&stage.join(name), &destination.join(name))?;
    }
    Ok(destination.join("opencorpora.bincache"))
}

fn require_magic(path: &std::path::Path, expected: &[u8; 4]) -> Result<()> {
    let mut input = std::fs::File::open(path)?;
    let mut magic = [0u8; 4];
    std::io::Read::read_exact(&mut input, &mut magic)?;
    if &magic != expected {
        anyhow::bail!(
            "unexpected format magic for {}: expected {}",
            path.display(),
            String::from_utf8_lossy(expected)
        );
    }
    Ok(())
}

fn validate_native_index_structure(
    path: &std::path::Path,
    magic: &[u8; 4],
    primary_bytes: u64,
) -> Result<NativeIndexHeader> {
    use std::io::Read as _;

    let file_len = std::fs::metadata(path)?.len();
    let header_bytes = if magic == b"RLI3" { 40u64 } else { 32u64 };
    let table_bytes = u64::from(MORPH_BUCKET_COUNT) * 12;
    let data_start = header_bytes + table_bytes;
    if file_len < data_start {
        anyhow::bail!(
            "native index {} is truncated: {} bytes, expected at least {}",
            path.display(),
            file_len,
            data_start
        );
    }

    let mut input = std::io::BufReader::new(std::fs::File::open(path)?);
    let mut base = [0u8; 28];
    input.read_exact(&mut base)?;
    if &base[..4] != magic {
        anyhow::bail!("unexpected native index magic in {}", path.display());
    }
    let header = NativeIndexHeader {
        cache_bytes: u64::from_le_bytes(base[4..12].try_into().unwrap()),
        modified_secs: u64::from_le_bytes(base[12..20].try_into().unwrap()),
        modified_nanos: u32::from_le_bytes(base[20..24].try_into().unwrap()),
        bucket_count: u32::from_le_bytes(base[24..28].try_into().unwrap()),
    };
    if header.bucket_count != MORPH_BUCKET_COUNT {
        anyhow::bail!(
            "unexpected bucket count in {}: {}",
            path.display(),
            header.bucket_count
        );
    }

    let mut count_bytes = [0u8; 4];
    input.read_exact(&mut count_bytes)?; // entry/record count
    if magic == b"RLI3" {
        let mut metadata_bytes = [0u8; 8];
        input.read_exact(&mut metadata_bytes)?;
        let metadata_offset = u64::from_le_bytes(metadata_bytes);
        if metadata_offset >= primary_bytes {
            anyhow::bail!(
                "form index metadata offset {} is outside RLM2 source ({} bytes)",
                metadata_offset,
                primary_bytes
            );
        }
    }

    let mut bucket = [0u8; 12];
    for bucket_id in 0..MORPH_BUCKET_COUNT {
        input.read_exact(&mut bucket)?;
        let offset = u64::from_le_bytes(bucket[..8].try_into().unwrap());
        let count = u32::from_le_bytes(bucket[8..12].try_into().unwrap());
        if count > 0 && (offset < data_start || offset >= file_len) {
            anyhow::bail!(
                "native index {} bucket {} points outside its data section",
                path.display(),
                bucket_id
            );
        }
    }
    Ok(header)
}

