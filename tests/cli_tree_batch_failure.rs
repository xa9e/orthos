use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn root() -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-tree-batch-failure-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn machine_tree_formats_do_not_emit_partial_reports_after_read_failure() {
    let root = root();
    fs::write(root.join("a-valid.md"), "Текст  с пробелом.\n").unwrap();
    fs::write(root.join("z-invalid.md"), [0xff, 0xfe, b'\n']).unwrap();
    let morph =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");

    for format in ["jsonl", "sarif"] {
        let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args([
                "check-tree",
                "--no-config",
                "--format",
                format,
                "--quiet",
                "--morph-lexicon",
            ])
            .arg(&morph)
            .arg(&root)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "format={format}");
        assert!(output.stdout.is_empty(), "format={format}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("failed to read UTF-8 file"));
    }

    fs::remove_dir_all(root).unwrap();
}
