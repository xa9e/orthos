use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir() -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("orthos-rule-digest-{}-{nonce}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    root
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

#[test]
fn doctor_and_sarif_report_the_same_rule_corpus_digest() {
    let root = fixture_dir();
    fs::write(root.join("bad.md"), "Я незнаю.\n").unwrap();

    let doctor = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["doctor", "--format", "json", "--morph-lexicon"])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        doctor.status.success(),
        "{}",
        String::from_utf8_lossy(&doctor.stderr)
    );
    let doctor: serde_json::Value = serde_json::from_slice(&doctor.stdout).unwrap();
    let digest = doctor["rules"]["sha256"].as_str().unwrap();
    assert_eq!(digest.len(), 64);
    assert!(digest.bytes().all(|byte| byte.is_ascii_hexdigit()));

    let sarif = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "bad.md",
            "--format",
            "sarif",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        sarif.status.success(),
        "{}",
        String::from_utf8_lossy(&sarif.stderr)
    );
    let sarif: serde_json::Value = serde_json::from_slice(&sarif.stdout).unwrap();
    assert_eq!(sarif["runs"][0]["properties"]["ruleCorpusSha256"], digest);
    assert_eq!(
        sarif["runs"][0]["properties"]["morphology"]["backend"],
        "demo-explicit"
    );
    assert_eq!(
        sarif["runs"][0]["properties"]["morphology"]["productionReady"],
        false
    );

    fs::remove_dir_all(root).unwrap();
}
