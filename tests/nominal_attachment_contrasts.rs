//! Black-box guard for attachment decisions. A correct warning does not make
//! an unsafe replacement acceptable; check the entire edited UTF-8 document.

use orthos::Span;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

const CASES: &str = include_str!("../testdata/fixtures/eval/nominal_attachment_contrasts.jsonl");

#[derive(Deserialize, Debug)]
struct Diagnostic {
    rule_id: String,
    span: Span,
    replacement: Option<String>,
    proof: Option<serde::de::IgnoredAny>,
}

#[derive(Deserialize)]
struct Response {
    id: usize,
    issues: Vec<Diagnostic>,
}

fn check_documents(lexicon: &Path, texts: &[&str]) -> Vec<Vec<Diagnostic>> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args([
            "check-jsonl",
            "--no-config",
            "--profile",
            "strict",
            "--morph-lexicon",
        ])
        .arg(lexicon)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut results = Vec::new();
    // Read each response before sending the next request. Proofs can fill
    // the output pipe before a whole batch of requests fits in the input.
    for (id, text) in texts.iter().enumerate() {
        let request = json!({"version": 1, "id": id, "text": text});
        writeln!(stdin, "{request}").unwrap();
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        let response: Response = serde_json::from_str(&line).unwrap();
        assert_eq!(response.id, id);
        results.push(response.issues);
    }
    drop(stdin);
    assert!(child.wait().unwrap().success());
    results
}

// The reduced demo lexicon lacks these participle forms or a complete
// object-role frame. Only a miss is tolerated, never a wrong diagnosis or
// edit. The benchmark still scores these as misses; the full cache must hit.
fn may_abstain(id: &str) -> bool {
    matches!(
        id.strip_prefix("nominal-attachment-contrasts/").unwrap(),
        "participle-error/02"
            | "role/05"
            | "case-conflict/01"
            | "case-conflict/02"
            | "case-conflict/03"
            | "case-conflict/04"
    )
}

fn verify(row: &Value, issues: &[Diagnostic], demo: bool) {
    let id = row["id"].as_str().unwrap();
    let text = row["input"].as_str().unwrap();
    let expected = &row["metadata"]["expected_issues"];
    if expected.as_array().unwrap().is_empty() {
        assert_eq!(row["correction"], text, "{id}");
        assert!(issues.is_empty(), "{id}: {issues:?}");
        return;
    }

    let [gold] = expected.as_array().unwrap().as_slice() else {
        panic!("{id}")
    };
    let rule = gold["rule_ids_any_of"][0].as_str().unwrap();
    assert_eq!(
        row["expectations"]["input_must_trigger"],
        json!([rule]),
        "{id}"
    );
    let policy = row["metadata"]["repair_policy"].as_str().unwrap();
    let forbidden = row["expectations"]["input_must_not_trigger"]
        .as_array()
        .unwrap();
    let targets = row["targets"].as_array().unwrap();
    let mut hits = 0;
    for issue in issues {
        assert!(
            !forbidden.iter().any(|r| r == &issue.rule_id),
            "{id}: {issue:?}"
        );
        if issue.rule_id == rule {
            hits += 1;
            let token: Span = serde_json::from_value(gold.clone()).unwrap();
            assert!(
                issue.span.start <= token.start && token.end <= issue.span.end,
                "{id}: {issue:?}"
            );
            assert!(issue.proof.is_some(), "{id}: missing proof");
            match policy {
                "required" => assert!(issue.replacement.is_some(), "{id}: {issue:?}"),
                "diagnostic-only" => assert!(issue.replacement.is_none(), "{id}: {issue:?}"),
                "optional" => (),
                _ => panic!("{id}: unexpected repair policy"),
            }
        }
        if let Some(replacement) = &issue.replacement {
            let mut repaired = text.to_owned();
            repaired.replace_range(issue.span.start..issue.span.end, replacement);
            assert!(
                targets.iter().any(|target| target == &repaired),
                "{id}: {repaired}"
            );
        }
    }
    assert!(
        hits == 1 || (hits == 0 && demo && may_abstain(id)),
        "{id}: {issues:?}"
    );
}

#[test]
fn attachments_preserve_clean_text_and_repair_only_proven_errors() {
    let rows = CASES
        .lines()
        .map(|s| serde_json::from_str::<Value>(s).unwrap())
        .collect::<Vec<_>>();
    let mut texts = rows
        .iter()
        .map(|row| row["input"].as_str().unwrap())
        .collect::<Vec<_>>();
    // Do not preload corrections as context for the erroneous inputs.
    for row in rows.iter().filter(|r| r["input"] != r["correction"]) {
        texts.extend(
            row["targets"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t.as_str().unwrap()),
        );
    }
    let count = |policy: &str| {
        rows.iter()
            .filter(|r| r["metadata"]["repair_policy"] == policy)
            .count()
    };
    assert_eq!(
        (
            count("required"),
            count("diagnostic-only"),
            count("optional")
        ),
        (14, 4, 18)
    );
    assert_eq!(rows.len(), 84);
    assert_eq!(
        texts
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        121
    ); // 36 corrections and one second valid instrumental.
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon");
    for name in ["demo_morph.tsv", "opencorpora.bincache"] {
        let path = dir.join(name);
        let demo = name == "demo_morph.tsv";
        if !demo && !path.exists() {
            continue;
        }
        eprintln!("checking nominal attachments with {name}");
        let results = check_documents(&path, &texts);
        for (row, issues) in rows.iter().zip(&results) {
            verify(row, issues, demo);
        }
        for (text, issues) in texts.iter().zip(&results).skip(rows.len()) {
            assert!(issues.is_empty(), "{name}, corrected {text}: {issues:?}");
        }
    }
}
