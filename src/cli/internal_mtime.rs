fn internal_set_mtime(path: PathBuf, secs: u64, nanos: u32) -> Result<()> {
    use std::fs::{FileTimes, OpenOptions};
    use std::time::{Duration, UNIX_EPOCH};

    if nanos >= 1_000_000_000 {
        anyhow::bail!("nanoseconds must be below 1000000000");
    }
    let modified = UNIX_EPOCH
        .checked_add(Duration::new(secs, nanos))
        .context("requested cache timestamp is outside supported system time range")?;
    let file = OpenOptions::new()
        .write(true)
        .open(&path)
        .with_context(|| format!("failed to open {} for timestamp update", path.display()))?;
    file.set_times(FileTimes::new().set_modified(modified))
        .with_context(|| format!("failed to set exact timestamp on {}", path.display()))?;
    Ok(())
}
