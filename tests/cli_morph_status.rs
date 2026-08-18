use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_path(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "orthos-morph-status-{label}-{}-{nonce}.tsv",
        std::process::id()
    ))
}

#[test]
fn morph_status_reports_explicit_lexicon_without_loading_it() {
    let path = fixture_path("explicit");
    fs::write(&path, "not even parsed by status\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["morph-status", "--format", "json", "--morph-lexicon"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["backend"], "explicit-lexicon");
    assert_eq!(report["discovery"], "explicit");
    assert_eq!(report["production_ready"], true);
    assert_eq!(report["exists"], true);
    fs::remove_file(path).unwrap();
}

#[test]
fn morph_status_require_production_rejects_bundled_demo_lexicon() {
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["morph-status", "--format", "json", "--morph-lexicon"])
        .arg(&demo)
        .arg("--require-production")
        .output()
        .unwrap();

    assert!(!output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["backend"], "demo-explicit");
    assert_eq!(report["production_ready"], false);
    assert!(
        report["recommendation"]
            .as_str()
            .is_some_and(|value| value.contains("production coverage"))
    );
}

#[test]
fn morph_status_require_production_rejects_missing_explicit_source() {
    let path = fixture_path("missing");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["morph-status", "--format", "json", "--morph-lexicon"])
        .arg(&path)
        .arg("--require-production")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["backend"], "missing-explicit-source");
    assert_eq!(report["production_ready"], false);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("production morphology is unavailable")
    );
}

#[test]
fn morph_status_require_production_rejects_invalid_binary_cache() {
    let path = fixture_path("invalid-binary").with_extension("bincache");
    fs::write(&path, b"not-an-rlm2-cache").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["morph-status", "--format", "json", "--morph-lexicon"])
        .arg(&path)
        .arg("--require-production")
        .output()
        .unwrap();
    let _ = fs::remove_file(&path);

    assert!(!output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["backend"], "invalid-binary-cache");
    assert_eq!(report["production_ready"], false);
    assert_eq!(report["exists"], true);
    assert!(
        report["recommendation"]
            .as_str()
            .is_some_and(|value| value.contains("invalid format magic"))
    );
}

fn write_status_sidecar(
    cache: &std::path::Path,
    suffix: &str,
    magic: &[u8; 4],
    stamp_len_delta: u64,
) -> std::path::PathBuf {
    use std::time::UNIX_EPOCH;

    let metadata = fs::metadata(cache).unwrap();
    let modified = metadata
        .modified()
        .unwrap()
        .duration_since(UNIX_EPOCH)
        .unwrap();
    let path = std::path::PathBuf::from(format!("{}{}", cache.display(), suffix));
    let mut bytes = Vec::new();
    bytes.extend_from_slice(magic);
    bytes.extend_from_slice(&(metadata.len() + stamp_len_delta).to_le_bytes());
    bytes.extend_from_slice(&modified.as_secs().to_le_bytes());
    bytes.extend_from_slice(&modified.subsec_nanos().to_le_bytes());
    bytes.extend_from_slice(&65_536u32.to_le_bytes());
    fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn morph_status_distinguishes_current_and_stale_native_indexes() {
    let cache = fixture_path("indexed").with_extension("bincache");
    fs::write(&cache, b"RLM2-test-cache").unwrap();
    let index = write_status_sidecar(&cache, ".idx", b"RLI3", 0);
    let lemma_index = write_status_sidecar(&cache, ".lidx", b"RLL1", 0);

    let current = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["morph-status", "--format", "json", "--morph-lexicon"])
        .arg(&cache)
        .args(["--require-production", "--require-indexes"])
        .output()
        .unwrap();
    assert!(
        current.status.success(),
        "{}",
        String::from_utf8_lossy(&current.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&current.stdout).unwrap();
    assert_eq!(report["indexes_ready"], true);
    assert_eq!(report["index_current"], true);
    assert_eq!(report["lemma_index_current"], true);

    let _ = fs::remove_file(&lemma_index);
    let stale_lemma_index = write_status_sidecar(&cache, ".lidx", b"RLL1", 1);
    let stale = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["morph-status", "--format", "json", "--morph-lexicon"])
        .arg(&cache)
        .arg("--require-indexes")
        .output()
        .unwrap();

    let _ = fs::remove_file(&cache);
    let _ = fs::remove_file(&index);
    let _ = fs::remove_file(&stale_lemma_index);
    assert!(!stale.status.success());
    let report: serde_json::Value = serde_json::from_slice(&stale.stdout).unwrap();
    assert_eq!(report["indexes_ready"], false);
    assert_eq!(report["index_exists"], true);
    assert_eq!(report["index_current"], true);
    assert_eq!(report["lemma_index_exists"], true);
    assert_eq!(report["lemma_index_current"], false);
    assert!(
        report["recommendation"]
            .as_str()
            .is_some_and(|value| value.contains("morph-install"))
    );
    assert!(String::from_utf8_lossy(&stale.stderr).contains("current morphology indexes"));
}

#[test]
fn morph_status_reports_installed_release_tag_marker() {
    let cache = fixture_path("release-tag").with_extension("bincache");
    fs::write(&cache, b"RLM2-test-cache").unwrap();
    fs::write(format!("{}.version", cache.display()), "morph-cache-v2\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["morph-status", "--format", "json", "--morph-lexicon"])
        .arg(&cache)
        .output()
        .unwrap();

    let _ = fs::remove_file(&cache);
    let _ = fs::remove_file(format!("{}.version", cache.display()));
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["release_tag"], "morph-cache-v2");
}

#[test]
fn morph_status_can_require_exact_release_marker() {
    let cache = fixture_path("release-pin").with_extension("bincache");
    fs::write(&cache, b"RLM2-test-cache").unwrap();
    let marker = std::path::PathBuf::from(format!("{}.version", cache.display()));
    fs::write(&marker, "morph-cache-v2\n").unwrap();

    let matching = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["morph-status", "--morph-lexicon"])
        .arg(&cache)
        .args(["--require-release", "morph-cache-v2"])
        .output()
        .unwrap();
    assert!(
        matching.status.success(),
        "{}",
        String::from_utf8_lossy(&matching.stderr)
    );

    let mismatch = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["morph-status", "--morph-lexicon"])
        .arg(&cache)
        .args(["--require-release", "other-release"])
        .output()
        .unwrap();
    assert!(!mismatch.status.success());
    assert!(String::from_utf8_lossy(&mismatch.stderr).contains("release mismatch"));

    let _ = fs::remove_file(cache);
    let _ = fs::remove_file(marker);
}

#[test]
fn detached_binary_recognizes_explicit_demo_content_as_nonproduction() {
    let root = fixture_path("detached-demo-content").with_extension("dir");
    fs::create_dir_all(&root).unwrap();
    let copied = root.join("orthos-copy");
    fs::copy(env!("CARGO_BIN_EXE_orthos"), &copied).unwrap();
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");
    let renamed_demo = root.join("custom-looking.tsv");
    fs::copy(&demo, &renamed_demo).unwrap();

    let output = Command::new(&copied)
        .args(["morph-status", "--morph-lexicon"])
        .arg(&renamed_demo)
        .arg("--require-production")
        .current_dir(&root)
        .env_remove("ORTHOS_HOME")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("production morphology is unavailable"),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn morph_status_recognizes_rlm2_magic_without_bincache_extension() {
    let path = fixture_path("magic-custom-extension").with_extension("rlm2");
    fs::write(&path, b"RLM2-test-cache").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["morph-status", "--format", "json", "--morph-lexicon"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["backend"], "binary-cache");
    assert_eq!(report["production_ready"], true);
    assert_eq!(report["indexes_ready"], false);
    let _ = fs::remove_file(path);
}

#[test]
fn morph_status_treats_uppercase_bincache_extension_as_binary_candidate() {
    let path = fixture_path("uppercase-extension").with_extension("BINCACHE");
    fs::write(&path, b"not-a-cache").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["morph-status", "--format", "json", "--morph-lexicon"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["backend"], "invalid-binary-cache");
    assert_eq!(report["production_ready"], false);
    let _ = fs::remove_file(path);
}
