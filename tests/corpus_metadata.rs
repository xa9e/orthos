use orthos::Corpus;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_rules_dir(test_name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock before unix epoch")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("orthos-{test_name}-{nanos}"));
    fs::create_dir_all(&dir).expect("create temp rules dir");
    dir
}

fn write_rules(dir: &Path, yaml: &str) {
    fs::write(dir.join("rules.yaml"), yaml).expect("write rule fixture");
}

fn load_error(dir: &Path) -> String {
    Corpus::load_dir(dir)
        .expect_err("fixture must be rejected")
        .to_string()
}

// Large metadata regression suites are sharded by validation concern.

include!("corpus_metadata/identity_and_sources.rs");
include!("corpus_metadata/extended_metadata.rs");
include!("corpus_metadata/examples_and_confidence.rs");
include!("corpus_metadata/rule_ids_patterns_sources.rs");
include!("corpus_metadata/detector_configuration.rs");

#[test]
fn embedded_rule_corpus_matches_checkout_rule_corpus() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let disk = Corpus::load_dir(root.join("rules")).expect("load checkout rules");
    let embedded = Corpus::load_embedded().expect("load embedded rules");

    assert_eq!(embedded.version(), disk.version());
    assert_eq!(embedded.sources().len(), disk.sources().len());
    assert_eq!(embedded.rules().len(), disk.rules().len());

    let disk_rule_ids = disk
        .rules()
        .iter()
        .map(|rule| rule.id.as_str())
        .collect::<Vec<_>>();
    let embedded_rule_ids = embedded
        .rules()
        .iter()
        .map(|rule| rule.id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(embedded_rule_ids, disk_rule_ids);

    let disk_source_ids = disk
        .sources()
        .iter()
        .map(|source| source.id.as_str())
        .collect::<Vec<_>>();
    let embedded_source_ids = embedded
        .sources()
        .iter()
        .map(|source| source.id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(embedded_source_ids, disk_source_ids);
}
