use serde_json::{Value, json};
use std::io::Write as _;
use std::process::{Command, Stdio};

fn run(operation: &str, profile: &str, content: &str) -> Vec<Value> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
    command
        .args([
            operation,
            "--no-config",
            "--profile",
            profile,
            "--morph-lexicon",
        ])
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/data/lexicon/demo_morph.tsv"
        ));
    if operation == "fix" {
        command.args(["--format", "json", "--quiet"]);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(content.as_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    if operation == "fix" {
        return vec![serde_json::from_slice(&result.stdout).unwrap()];
    }
    String::from_utf8(result.stdout)
        .unwrap()
        .lines()
        .map(|row| serde_json::from_str(row).unwrap())
        .collect()
}

#[test]
fn chat_produces_real_corrections_without_rewriting_the_message_style() {
    let draft = "незнаю но если подумать обстрактно";
    let fixed = "не знаю но если подумать абстрактно";
    let input = format!("{}\n", json!({"version":1,"id":"draft","text":draft}));
    let rows = run("check-jsonl", "chat", &input);
    assert_eq!(rows[0]["id"], "draft");
    let issues = rows[0]["issues"].as_array().unwrap();
    assert_eq!(issues.len(), 2, "{issues:#?}");
    for (issue, (typo, suggestion)) in issues
        .iter()
        .zip([("незнаю", "не знаю"), ("обстрактно", "абстрактно")])
    {
        let start = issue["span"]["start"].as_u64().unwrap() as usize;
        let end = issue["span"]["end"].as_u64().unwrap() as usize;
        assert_eq!(&draft[start..end], typo);
        assert_eq!(issue["replacement"], suggestion);
    }
    let rows = run("fix", "chat", draft);
    assert_eq!(rows[0]["text"], fixed);
    assert_eq!(rows[0]["applied_fixes"], 2);
    let rows = run("fix", "chat", fixed);
    assert_eq!(rows[0]["text"], fixed);
    assert_eq!(rows[0]["changed"], false);
}

#[test]
fn chat_is_quiet_on_intentional_informal_writing_but_document_check_is_unchanged() {
    let messages = [
        "привет как дела",
        "ок спасибо",
        "если подумать абстрактно",
        "ну я не знаю",
        "щас буду",
        "🙂 это не точно",
        "я  чуть позже",
        "я написал `незнаю` как пример",
        "абстрактно не то же самое что конкретно",
    ];
    let input = messages
        .iter()
        .enumerate()
        .map(|(id, msg)| format!("{}\n", json!({"version": 1, "id":id, "text":msg})))
        .collect::<String>();
    let rows = run("check-jsonl", "chat", &input);
    assert_eq!(rows.len(), messages.len());
    for (row, message) in rows.iter().zip(messages) {
        assert_eq!(row["issues"], json!([]), "{message}: {}", row["issues"]);
    }
    let input = format!("{}\n", json!({"version":1,"id":"doc","text":"привет мир"}));
    for profile in ["default", "strict"] {
        let rows = run("check-jsonl", profile, &input);
        let rules: Vec<_> = rows[0]["issues"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|issue| issue["rule_id"].as_str())
            .collect();
        assert!(rules.contains(&"ru.orthography.sentence_initial_capital"));
        assert!(rules.contains(&"ru.punctuation.sentence_terminal"));
    }
}
