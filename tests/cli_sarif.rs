use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_dir(label: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-sarif-{label}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn sarif_command(root: &std::path::Path, path: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
    command
        .args([
            "check-tree",
            "--format",
            "sarif",
            "--profile",
            "strict",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .arg(path)
        .current_dir(root);
    command
}

#[test]
fn check_tree_sarif_contains_rules_locations_and_replacement_candidates() {
    let root = fixture_dir("shape");
    let path = root.join("space name.md");
    fs::write(&path, "Я незнаю , что делать.\n").unwrap();

    let output = sarif_command(&root, std::path::Path::new("space name.md"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["version"], "2.1.0");
    assert_eq!(report["runs"][0]["columnKind"], "unicodeCodePoints");
    assert_eq!(
        report["runs"][0]["newlineSequences"],
        serde_json::json!(["\n"])
    );
    assert_eq!(report["runs"][0]["tool"]["driver"]["name"], "Orthos");
    assert_eq!(
        report["runs"][0]["tool"]["driver"]["semanticVersion"],
        env!("CARGO_PKG_VERSION")
    );
    let rule_digest = report["runs"][0]["properties"]["ruleCorpusSha256"]
        .as_str()
        .expect("rule corpus digest");
    assert_eq!(rule_digest.len(), 64);
    assert!(rule_digest.bytes().all(|byte| byte.is_ascii_hexdigit()));

    let rules = report["runs"][0]["tool"]["driver"]["rules"]
        .as_array()
        .unwrap();
    assert!(!rules.is_empty());
    let ids = rules
        .iter()
        .map(|rule| rule["id"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert!(ids.windows(2).all(|pair| pair[0] <= pair[1]));

    let results = report["runs"][0]["results"].as_array().unwrap();
    for result in results {
        assert!(
            ids.contains(&result["ruleId"].as_str().unwrap()),
            "every SARIF result must reference a declared active rule"
        );
    }
    let spacing = results
        .iter()
        .find(|result| result["ruleId"] == "ru.punctuation.no_space_before_mark")
        .expect("spacing issue in SARIF results");
    assert_eq!(spacing["level"], "error");
    assert_eq!(
        spacing["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "space%20name.md"
    );
    assert_eq!(
        spacing["locations"][0]["physicalLocation"]["region"]["startLine"],
        1
    );
    assert_eq!(spacing["properties"]["replacementCandidate"], ",");
    assert!(spacing.get("fixes").is_none());

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_tree_sarif_is_deterministic_across_document_workers() {
    let root = fixture_dir("deterministic");
    fs::write(root.join("b.md"), "Я незнаю.\n").unwrap();
    fs::write(root.join("a.md"), "слово , слово.\n").unwrap();

    let first = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            ".",
            "--format",
            "sarif",
            "--jobs",
            "1",
            "--profile",
            "strict",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    let second = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            ".",
            "--format",
            "sarif",
            "--jobs",
            "4",
            "--profile",
            "strict",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(first.status.success());
    assert!(second.status.success());
    assert_eq!(first.stdout, second.stdout);

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_tree_sarif_stays_valid_when_fail_on_returns_findings_status() {
    let root = fixture_dir("fail-on");
    fs::write(root.join("bad.md"), "Я незнаю.\n").unwrap();

    let mut command = sarif_command(&root, std::path::Path::new("bad.md"));
    command.args(["--fail-on", "warning"]);
    let output = command.output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(!report["runs"][0]["results"].as_array().unwrap().is_empty());

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn check_tree_sarif_respects_rule_selection_and_allows_empty_shards() {
    let root = fixture_dir("selection-empty");
    fs::write(root.join("bad.md"), "Я незнаю , что делать.\n").unwrap();

    let selected = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "bad.md",
            "--format",
            "sarif",
            "--rule-id",
            "ru.punctuation.no_space_before_mark",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(selected.status.success());
    let report: serde_json::Value = serde_json::from_slice(&selected.stdout).unwrap();
    let rules = report["runs"][0]["tool"]["driver"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0]["id"], "ru.punctuation.no_space_before_mark");
    assert!(
        report["runs"][0]["results"]
            .as_array()
            .unwrap()
            .iter()
            .all(|result| result["ruleId"] == "ru.punctuation.no_space_before_mark")
    );

    let empty = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-tree",
            "--allow-empty",
            "--format",
            "sarif",
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(empty.status.success());
    let report: serde_json::Value = serde_json::from_slice(&empty.stdout).unwrap();
    assert!(report["runs"][0]["results"].as_array().unwrap().is_empty());

    fs::remove_dir_all(root).unwrap();
}
