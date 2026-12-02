use orthos::MorphLexicon;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const RULE: &str = "ru.orthography.tsya_tsya_context_heuristic";

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(cache: &Path, mode: &str, input: &str) -> serde_json::Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            mode,
            "--no-config",
            "--profile",
            "strict",
            "--morph-lexicon",
        ])
        .arg(cache)
        .args(["--no-curated-morph-supplement", "--rule-id", RULE])
        .args(if mode == "check" {
            vec!["--format", "json"]
        } else {
            vec![]
        })
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn indexed_cache_loads_missing_source_candidates_in_isolated_and_streaming_modes() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = Scratch(
        std::env::temp_dir().join(format!("orthos-tsya-native-{}-{nonce}", std::process::id())),
    );
    std::fs::create_dir(&root.0).unwrap();
    let cache = root.0.join("fixture.bincache");
    let lexicon = MorphLexicon::parse_tsv(concat!(
        "решил\tрешить\tVERB\tVERB|sing|past|masc|indc\n",
        "учиться\tучиться\tVERB\tINFN|imperf\n",
        "учится\tучиться\tVERB\tVERB|sing|3per|pres|indc\n",
        "обновляться\tобновляться\tVERB\tINFN|imperf\n",
    ));
    lexicon.save_cache(&cache).unwrap();
    MorphLexicon::ensure_cache_indexes(&cache).unwrap();
    let cases = [
        ("Решил снова учится.", "учится", "учиться"),
        ("Он снова учиться.", "учиться", "учится"),
        ("Надо обновлятся.", "обновлятся", "обновляться"),
    ];
    for (input, word, replacement) in cases {
        let result = run(&cache, "check", input);
        let issues = result.as_array().unwrap();
        assert_eq!(issues.len(), 1, "{input}: {result}");
        assert_eq!(issues[0]["replacement"], replacement);
        let span = &issues[0]["span"];
        let start = span["start"].as_u64().unwrap() as usize;
        let end = span["end"].as_u64().unwrap() as usize;
        assert_eq!(&input[start..end], word);
        assert_eq!(
            run(&cache, "check", &input.replace(word, replacement)),
            serde_json::json!([])
        );
        let request = serde_json::json!({"version":1,"id":1,"text":input}).to_string() + "\n";
        let result = run(&cache, "check-jsonl", &request);
        assert!(result.to_string().contains(replacement), "{result}");
        assert!(result.to_string().contains(RULE), "{result}");
    }
}
