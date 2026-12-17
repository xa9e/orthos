use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "orthos-morph-resource-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&path).expect("create scratch directory");
    path
}

fn write_mock_native_cache(path: &std::path::Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"RLM2-status-fixture").unwrap();
    let metadata = fs::metadata(path).unwrap();
    let modified = metadata
        .modified()
        .unwrap()
        .duration_since(UNIX_EPOCH)
        .unwrap();
    for (suffix, magic) in [(".idx", b"RLI3"), (".lidx", b"RLL1")] {
        let mut header = Vec::new();
        header.extend_from_slice(magic);
        header.extend_from_slice(&metadata.len().to_le_bytes());
        header.extend_from_slice(&modified.as_secs().to_le_bytes());
        header.extend_from_slice(&modified.subsec_nanos().to_le_bytes());
        header.extend_from_slice(&65_536u32.to_le_bytes());
        fs::write(format!("{}{}", path.display(), suffix), header).unwrap();
    }
}

#[test]
fn detached_binary_discovers_per_user_xdg_morphology() {
    let cwd = scratch_dir("xdg-cwd");
    let bin_dir = scratch_dir("xdg-bin");
    let data_home = scratch_dir("xdg-data");
    let copied = bin_dir.join("orthos-copy");
    fs::copy(env!("CARGO_BIN_EXE_orthos"), &copied).expect("copy test binary");
    let cache = data_home.join("orthos/lexicon/opencorpora.bincache");
    write_mock_native_cache(&cache);

    let output = Command::new(&copied)
        .args([
            "morph-status",
            "--format",
            "json",
            "--require-production",
            "--require-indexes",
        ])
        .env_remove("ORTHOS_HOME")
        .env_remove("ORTHOS_MORPH_CACHE")
        .env("XDG_DATA_HOME", &data_home)
        .current_dir(&cwd)
        .output()
        .expect("run detached morph-status");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["path"], cache.display().to_string());
    assert_eq!(report["discovery"], "user");
    assert_eq!(report["production_ready"], true);
    assert_eq!(report["indexes_ready"], true);

    let _ = fs::remove_dir_all(&cwd);
    let _ = fs::remove_dir_all(&bin_dir);
    let _ = fs::remove_dir_all(&data_home);
}

#[test]
fn morph_cache_environment_variable_overrides_default_discovery() {
    let cwd = scratch_dir("env-cache-cwd");
    let missing = cwd.join("custom-cache.bincache");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["morph-status", "--format", "json"])
        .env("ORTHOS_MORPH_CACHE", &missing)
        .current_dir(&cwd)
        .output()
        .expect("run morph-status with env override");
    let _ = fs::remove_dir_all(&cwd);

    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["path"], missing.display().to_string());
    assert_eq!(report["discovery"], "env:ORTHOS_MORPH_CACHE");
    assert_eq!(report["backend"], "missing-production-cache");
}
