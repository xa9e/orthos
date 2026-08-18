use std::fs;
use std::io::Write as _;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn demo_morph() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv")
}

fn root() -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "orthos-machine-determinism-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn check_json(strategy: &str, text: &str) -> Vec<u8> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check",
            "--no-config",
            "--profile",
            "strict",
            "--format",
            "json",
            "--execution-strategy",
            strategy,
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    output.stdout
}

#[test]
fn check_json_is_identical_between_serial_and_deterministic_parallel() {
    let text = "Я незнаю , что делать. Ответ ответ был неверным.\n";
    assert_eq!(
        check_json("serial", text),
        check_json("deterministic-parallel", text)
    );
}

fn check_jsonl(strategy: &str, requests: &str) -> Vec<u8> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-jsonl",
            "--no-config",
            "--profile",
            "strict",
            "--execution-strategy",
            strategy,
            "--morph-lexicon",
        ])
        .arg(demo_morph())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(requests.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    output.stdout
}

#[test]
fn check_jsonl_is_identical_between_serial_and_deterministic_parallel() {
    let requests = concat!(
        "{\"version\":1,\"id\":1,\"text\":\"Я незнаю , что делать.\"}\n",
        "{\"version\":1,\"id\":2,\"text\":\"Ответ ответ был неверным.\"}\n",
        "{\"version\":1,\"id\":3,\"text\":\"Чистый текст.\"}\n",
    );
    assert_eq!(
        check_jsonl("serial", requests),
        check_jsonl("deterministic-parallel", requests)
    );
}

#[test]
fn check_tree_jsonl_is_identical_across_worker_counts_and_rule_strategies() {
    let root = root();
    fs::create_dir_all(root.join(".git")).unwrap();
    for (name, text) in [
        ("c.md", "Я незнаю.\n"),
        ("a.md", "слово , тест.\n"),
        ("b.txt", "Ответ ответ.\n"),
    ] {
        fs::write(root.join(name), text).unwrap();
    }

    let run = |jobs: &str, strategy: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args([
                "check-tree",
                "--no-config",
                "--profile",
                "strict",
                "--format",
                "jsonl",
                "--quiet",
                "--jobs",
                jobs,
                "--execution-strategy",
                strategy,
                "--morph-lexicon",
            ])
            .arg(demo_morph())
            .arg(".")
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    };

    let serial = run("1", "serial");
    assert_eq!(serial, run("4", "serial"));
    assert_eq!(serial, run("4", "deterministic-parallel"));

    let paths = String::from_utf8(serial)
        .unwrap()
        .lines()
        .map(|line| {
            serde_json::from_str::<serde_json::Value>(line).unwrap()["path_uri"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect::<Vec<_>>();
    assert_eq!(paths, vec!["a.md", "b.txt", "c.md"]);

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn fix_tree_jsonl_preview_is_identical_across_worker_counts() {
    let root = root();
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::write(root.join("b.md"), "Текст  с пробелом.\n").unwrap();
    fs::write(root.join("a.md"), "слово , тест.\n").unwrap();

    let run = |jobs: &str, strategy: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args([
                "fix-tree",
                "--no-config",
                "--profile",
                "strict",
                "--format",
                "jsonl",
                "--quiet",
                "--jobs",
                jobs,
                "--execution-strategy",
                strategy,
                "--morph-lexicon",
            ])
            .arg(demo_morph())
            .arg(".")
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    };

    let serial = run("1", "serial");
    assert_eq!(serial, run("4", "serial"));
    assert_eq!(serial, run("4", "deterministic-parallel"));
    assert_eq!(String::from_utf8(serial).unwrap().lines().count(), 2);

    fs::remove_dir_all(root).unwrap();
}
