fn download_verified_asset(
    base_url: &str,
    name: &str,
    expected: &str,
    destination: &std::path::Path,
) -> Result<()> {
    let temp = unique_sibling(destination, "part");
    let result = (|| -> Result<()> {
        eprintln!("downloading {name}");
        fetch_url(&release_url(base_url, name), &temp)?;
        let actual = sha256_file(&temp)?;
        if actual != expected {
            anyhow::bail!(
                "checksum mismatch for {name}: expected {expected}, actual {actual}"
            );
        }
        replace_file(&temp, destination)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

fn fetch_url(url: &str, destination: &std::path::Path) -> Result<()> {
    let temp = unique_sibling(destination, "fetch");
    let result = (|| -> Result<()> {
        if let Some(path) = local_file_url_path(url)? {
            let mut input = std::fs::File::open(&path)
                .with_context(|| format!("failed to open local release asset {}", path.display()))?;
            let mut output = std::fs::File::create(&temp)?;
            std::io::copy(&mut input, &mut output)?;
            output.sync_all()?;
        } else if url.starts_with("https://") || url.starts_with("http://") {
            fetch_http_with_retry(url, &temp)?;
        } else {
            anyhow::bail!("unsupported morphology release URL: {url}");
        }
        replace_file(&temp, destination)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

fn fetch_http_with_retry(url: &str, destination: &std::path::Path) -> Result<()> {
    let mut last_error = None;
    for attempt in 1..=3 {
        let result = (|| -> Result<()> {
            let response = ureq::get(url)
                .call()
                .map_err(|error| anyhow::anyhow!("failed to download {url}: {error}"))?;
            let total = response
                .headers()
                .get("content-length")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<u64>().ok());
            let mut input = response.into_body().into_reader();
            let mut output = std::fs::File::create(destination)?;
            copy_download(url, &mut input, &mut output, total)
                .with_context(|| format!("failed while downloading {url}"))?;
            output.sync_all()?;
            Ok(())
        })();
        match result {
            Ok(()) => return Ok(()),
            Err(error) => {
                last_error = Some(error);
                if attempt < 3 {
                    eprintln!("download attempt {attempt}/3 failed; retrying {url}");
                    std::thread::sleep(std::time::Duration::from_secs(1));
                }
            }
        }
    }
    Err(last_error.expect("at least one download attempt ran"))
}

fn copy_download(
    url: &str,
    input: &mut impl std::io::Read,
    output: &mut impl std::io::Write,
    total: Option<u64>,
) -> std::io::Result<u64> {
    use std::io::IsTerminal;

    let interactive = std::io::stderr().is_terminal();
    let label = url.rsplit('/').next().filter(|value| !value.is_empty()).unwrap_or("asset");
    let mut buffer = [0u8; 128 * 1024];
    let mut written = 0u64;
    let mut next_report = 1024 * 1024;
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        output.write_all(&buffer[..count])?;
        written += count as u64;
        if interactive && written >= next_report {
            print_download_progress(label, written, total);
            next_report = written.saturating_add(1024 * 1024);
        }
    }
    if interactive {
        print_download_progress(label, written, total);
        eprintln!();
    }
    Ok(written)
}

fn print_download_progress(label: &str, written: u64, total: Option<u64>) {
    let mib = written as f64 / (1024.0 * 1024.0);
    match total.filter(|total| *total > 0) {
        Some(total) => {
            let total_mib = total as f64 / (1024.0 * 1024.0);
            let percent = (written as f64 / total as f64 * 100.0).min(100.0);
            eprint!("\r{label}: {mib:.1}/{total_mib:.1} MiB ({percent:.0}%)");
        }
        None => eprint!("\r{label}: {mib:.1} MiB"),
    }
}

fn local_file_url_path(url: &str) -> Result<Option<PathBuf>> {
    let Some(encoded) = url.strip_prefix("file://") else {
        return Ok(None);
    };
    #[cfg(windows)]
    let encoded = encoded.strip_prefix("localhost/").unwrap_or(encoded);
    #[cfg(not(windows))]
    let encoded = if encoded.starts_with("localhost/") {
        &url["file://localhost".len()..]
    } else {
        encoded
    };
    let bytes = encoded.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut cursor = 0;
    while cursor < bytes.len() {
        if bytes[cursor] == b'%' {
            let pair = bytes
                .get(cursor + 1..cursor + 3)
                .ok_or_else(|| anyhow::anyhow!("invalid percent escape in file URL: {url}"))?;
            let hex = std::str::from_utf8(pair)?;
            decoded.push(
                u8::from_str_radix(hex, 16)
                    .with_context(|| format!("invalid percent escape in file URL: {url}"))?,
            );
            cursor += 3;
        } else {
            decoded.push(bytes[cursor]);
            cursor += 1;
        }
    }
    let decoded = String::from_utf8(decoded).context("file URL path is not UTF-8")?;
    #[cfg(windows)]
    let decoded = if decoded.starts_with('/') && decoded.as_bytes().get(2) == Some(&b':') {
        decoded[1..].to_owned()
    } else {
        decoded
    };
    Ok(Some(PathBuf::from(decoded)))
}

fn checksum_for_asset(sums: &str, name: &str) -> Result<String> {
    for line in sums.lines() {
        let mut fields = line.split_whitespace();
        let Some(digest) = fields.next() else { continue };
        let Some(file) = fields.next() else { continue };
        if file.trim_start_matches('*') == name
            && digest.len() == 64
            && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Ok(digest.to_ascii_lowercase());
        }
    }
    anyhow::bail!("SHA256SUMS does not contain a valid checksum for {name}")
}

fn sha256_file(path: &std::path::Path) -> Result<String> {
    use sha2::Digest;
    let mut input = std::fs::File::open(path)?;
    let mut hasher = sha2::Sha256::new();
    let mut buffer = [0u8; 128 * 1024];
    loop {
        let count = std::io::Read::read(&mut input, &mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn decompress_zstd(source: &std::path::Path, destination: &std::path::Path) -> Result<()> {
    let input = std::fs::File::open(source)?;
    let mut decoder = zstd::stream::read::Decoder::new(input)?;
    let mut output = std::fs::File::create(destination)?;
    std::io::copy(&mut decoder, &mut output)?;
    output.sync_all()?;
    Ok(())
}


fn replace_file(source: &std::path::Path, destination: &std::path::Path) -> Result<()> {
    match std::fs::rename(source, destination) {
        Ok(()) => Ok(()),
        Err(first) if destination.exists() => {
            std::fs::remove_file(destination)?;
            std::fs::rename(source, destination).with_context(|| {
                format!(
                    "failed to replace {} with {} after rename error: {first}",
                    destination.display(),
                    source.display()
                )
            })
        }
        Err(error) => Err(error).with_context(|| {
            format!("failed to move {} to {}", source.display(), destination.display())
        }),
    }
}

fn release_url(base: &str, asset: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), asset)
}

fn validate_morph_release_tag(version: &str) -> Result<()> {
    if version.is_empty()
        || !version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        anyhow::bail!("invalid morphology release tag: {version}");
    }
    Ok(())
}

fn unique_child(parent: &std::path::Path, prefix: &str) -> PathBuf {
    parent.join(format!(
        "{prefix}.{}.{}",
        std::process::id(),
        unique_nonce()
    ))
}

fn unique_sibling(path: &std::path::Path, suffix: &str) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!(".{name}.{suffix}.{}.{}", std::process::id(), unique_nonce()))
}

fn unique_nonce() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |value| value.as_nanos())
}

#[cfg(test)]
mod morph_release_io_tests {
    use super::*;

    #[test]
    fn checksum_parser_selects_exact_asset() {
        let sums = format!("{}  a.zst\n{}  b.zst\n", "a".repeat(64), "B".repeat(64));
        assert_eq!(checksum_for_asset(&sums, "b.zst").unwrap(), "b".repeat(64));
        assert!(checksum_for_asset(&sums, "missing.zst").is_err());
    }

    #[test]
    fn file_url_decoder_handles_spaces() {
        let path = local_file_url_path("file:///tmp/release%20cache/a.zst")
            .unwrap()
            .unwrap();
        assert_eq!(path, PathBuf::from("/tmp/release cache/a.zst"));
    }

    #[test]
    fn download_copy_preserves_bytes() {
        let source = b"abc123".repeat(1000);
        let mut input = std::io::Cursor::new(&source);
        let mut output = Vec::new();
        let copied = copy_download("https://example.invalid/a.zst", &mut input, &mut output, Some(source.len() as u64)).unwrap();
        assert_eq!(copied, source.len() as u64);
        assert_eq!(output, source);
    }
}
