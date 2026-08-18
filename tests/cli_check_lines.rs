use serde_json::Value;
use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_input_path() -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "orthos-check-lines-{}-{nonce}.txt",
        std::process::id()
    ))
}

#[test]
fn check_lines_keeps_documents_and_coordinates_isolated() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let input = temp_input_path();
    fs::write(&input, "Текст  с лишним пробелом.\n\nТекст без ошибки.\n")
        .expect("line-isolated fixture writes");

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .arg("check-lines")
        .arg(&input)
        .arg("--rules")
        .arg(root.join("rules"))
        .arg("--profile")
        .arg("strict")
        .arg("--rule-id")
        .arg("ru.typography.multiple_spaces")
        .output()
        .expect("check-lines executes");
    let _ = fs::remove_file(input);

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = String::from_utf8(output.stdout)
        .expect("UTF-8 output")
        .lines()
        .map(|line| serde_json::from_str::<Vec<Value>>(line).expect("JSON issue array"))
        .collect::<Vec<_>>();

    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].len(), 1);
    assert!(rows[1].is_empty());
    assert!(rows[2].is_empty());
    assert_eq!(rows[0][0]["rule_id"], "ru.typography.multiple_spaces");
    assert_eq!(rows[0][0]["start"]["line"], 1);
    assert_eq!(rows[0][0]["end"]["line"], 1);
}

#[test]
fn check_lines_fail_on_emits_all_jsonl_before_exit_two() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let input = temp_input_path();
    fs::write(&input, "Текст  с пробелом.\nЧистый текст.\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-lines",
            "--no-config",
            "--profile",
            "strict",
            "--rule-id",
            "ru.typography.multiple_spaces",
            "--fail-on",
            "warning",
            "--morph-lexicon",
        ])
        .arg(root.join("data/lexicon/demo_morph.tsv"))
        .arg(&input)
        .output()
        .unwrap();
    let _ = fs::remove_file(input);

    assert_eq!(output.status.code(), Some(2));
    let rows = String::from_utf8(output.stdout).unwrap();
    assert_eq!(rows.lines().count(), 2);
    assert!(rows.contains("ru.typography.multiple_spaces"));
}

#[test]
fn check_lines_project_fail_on_applies_and_cli_threshold_overrides_it() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let input = temp_input_path();
    let config = input.with_extension("orthos.yaml");
    fs::write(&input, "Текст  с пробелом.\n").unwrap();
    fs::write(&config, "version: 1\nfail_on: warning\n").unwrap();

    let base = [
        "check-lines",
        "--profile",
        "strict",
        "--rule-id",
        "ru.typography.multiple_spaces",
        "--config",
    ];
    let from_config = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(base)
        .arg(&config)
        .arg("--morph-lexicon")
        .arg(root.join("data/lexicon/demo_morph.tsv"))
        .arg(&input)
        .output()
        .unwrap();
    assert_eq!(from_config.status.code(), Some(2));

    let overridden = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(base)
        .arg(&config)
        .args(["--fail-on", "error", "--morph-lexicon"])
        .arg(root.join("data/lexicon/demo_morph.tsv"))
        .arg(&input)
        .output()
        .unwrap();
    assert!(
        overridden.status.success(),
        "{}",
        String::from_utf8_lossy(&overridden.stderr)
    );

    let _ = fs::remove_file(input);
    let _ = fs::remove_file(config);
}

#[test]
fn check_lines_can_require_production_morphology_without_project_config() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let input = temp_input_path();
    fs::write(&input, "Чистый текст.\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-lines",
            "--no-config",
            "--require-production",
            "--morph-lexicon",
        ])
        .arg(root.join("data/lexicon/demo_morph.tsv"))
        .arg(&input)
        .output()
        .unwrap();
    let _ = fs::remove_file(input);

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("production morphology is unavailable"),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn check_lines_accepts_pinned_indexed_morphology_requirements() {
    let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = temp_input_path().with_extension("dir");
    fs::create_dir_all(&root).unwrap();
    let input = root.join("input.txt");
    let cache = root.join("production.bincache");
    fs::write(&input, "Чистый текст.\n").unwrap();

    let compiled = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["compile-lexicon", "--input"])
        .arg(manifest.join("data/lexicon/demo_morph.tsv"))
        .arg("--output")
        .arg(&cache)
        .arg("--with-indexes")
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    fs::write(format!("{}.version", cache.display()), "line-release-v1\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-lines",
            "--no-config",
            "--require-production",
            "--require-indexes",
            "--require-release",
            "line-release-v1",
            "--morph-lexicon",
        ])
        .arg(&cache)
        .arg(&input)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = String::from_utf8(output.stdout).unwrap();
    assert_eq!(rows.lines().count(), 1);

    fs::remove_dir_all(root).unwrap();
}
