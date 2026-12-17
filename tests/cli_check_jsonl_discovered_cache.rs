use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn scratch_path(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "orthos-check-jsonl-discovery-{label}-{}-{nonce}",
        std::process::id()
    ))
}

#[test]
fn check_jsonl_does_not_silently_demo_fallback_when_discovered_cache_is_broken() {
    let root = scratch_path("broken-default-cache");
    std::fs::create_dir_all(&root).unwrap();
    let cache = root.join("opencorpora.bincache");
    let compile = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["compile-lexicon", "--input"])
        .arg(demo_morph())
        .arg("--output")
        .arg(&cache)
        // Intentionally omit --with-indexes: discovered production streaming
        // must reject this rather than quietly switching to demo morphology.
        .output()
        .unwrap();
    assert!(compile.status.success());

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-jsonl", "--no-config"])
        .env("ORTHOS_MORPH_CACHE", &cache)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("current morphology indexes are unavailable"),
        "stderr={stderr}"
    );
    assert!(
        !stderr.contains("using bundled demo morphology"),
        "stderr={stderr}"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn normal_checks_reject_missing_dictionary_without_emitting_clean_output() {
    let root = scratch_path("missing-production-cache");
    let missing = root.join("opencorpora.bincache");
    for entry in ["check", "check-lines", "check-jsonl", "fix"] {
        let result = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args([entry, "--no-config"])
            .env("ORTHOS_MORPH_CACHE", &missing)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1), "{entry}");
        assert!(result.stdout.is_empty(), "{entry}");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains("production morphology is unavailable"),
            "{entry}: {stderr}"
        );
        assert!(stderr.contains("orthos morph-install"), "{entry}: {stderr}");
    }
}

#[test]
fn compiled_test_lexicon_is_not_a_full_discovered_dictionary() {
    let root = scratch_path("compiled-demo");
    std::fs::create_dir_all(&root).unwrap();
    let cache = root.join("opencorpora.bincache");
    let binary = env!("CARGO_BIN_EXE_orthos");
    let built = Command::new(binary)
        .args(["compile-lexicon", "--input"])
        .arg(demo_morph())
        .arg("--output")
        .arg(&cache)
        .arg("--with-indexes")
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );

    let status = Command::new(binary)
        .args(["morph-status", "--format", "json"])
        .env("ORTHOS_MORPH_CACHE", &cache)
        .output()
        .unwrap();
    assert!(
        status.status.success(),
        "{}",
        String::from_utf8_lossy(&status.stderr)
    );
    let status: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(status["indexes_ready"], true);
    assert_eq!(status["full_opencorpora"], false);

    let checked = Command::new(binary)
        .args(["check-jsonl", "--no-config"])
        .env("ORTHOS_MORPH_CACHE", &cache)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(checked.status.code(), Some(1));
    assert!(checked.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&checked.stderr).contains("not full OpenCorpora"),
        "{}",
        String::from_utf8_lossy(&checked.stderr)
    );
    std::fs::remove_dir_all(root).unwrap();
}
