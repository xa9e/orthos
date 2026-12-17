//! Contrast relative roles without sharing evidence between documents. Verify
//! every proposed edit in context, including edits from other rule families.
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

// Known sparse-lexicon debt: demo lacks the first coordinated noun in
// this pair. The independent report still counts a singular choice as
// unsafe and the warning on the plural alternative as a false positive.
const SPARSE_PAIR: &str = "relative-role-contrasts/ambiguous-reference/01";
const CASES: &str = include_str!("../testdata/fixtures/eval/relative_role_contrasts.jsonl");

fn cli(mode: &str, lexicon: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
    command
        .args([
            mode,
            "--no-config",
            "--profile",
            "strict",
            "--morph-lexicon",
        ])
        .arg(lexicon)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    command
}

fn check_matrix(lexicon: &Path, demo: bool) {
    let rows: Vec<Value> = CASES
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    let mut child = cli("check-jsonl", lexicon).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut check = |id: &str, text: &str| {
        let request = json!({"id": id, "version": 1, "text": text});
        writeln!(stdin, "{request}").unwrap();
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        let response: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(response["id"], id);
        assert_eq!(response["version"], 1);
        response["issues"].as_array().unwrap().clone()
    };

    let (mut clean, mut detected, mut required, mut controls) = (0, 0, 0, 0);
    for row in &rows {
        let id = row["id"].as_str().unwrap();
        let text = row["input"].as_str().unwrap();
        let issues = check(id, text);
        let expected = row["metadata"]["expected_issues"].as_array().unwrap();
        if expected.is_empty() {
            clean += 1;
            assert!(issues.is_empty(), "{lexicon:?} {id}: {issues:?}");
            continue;
        }
        let [gold] = expected.as_slice() else {
            panic!("{id}")
        };
        let policy = row["metadata"]["repair_policy"].as_str().unwrap();
        let mut hits = 0;
        for issue in &issues {
            let start = issue["span"]["start"].as_u64().unwrap() as usize;
            let end = issue["span"]["end"].as_u64().unwrap() as usize;
            let hit = gold["rule_ids_any_of"]
                .as_array()
                .unwrap()
                .contains(&issue["rule_id"]);
            if hit {
                hits += 1;
                assert!(start <= gold["start"].as_u64().unwrap() as usize);
                assert!(end >= gold["end"].as_u64().unwrap() as usize);
                assert!(issue["proof"].is_object(), "{id}: {issue}");
                if policy == "required" {
                    required += 1;
                    assert!(issue["replacement"].is_string(), "{id}: {issue}");
                }
            }
            if let Some(edit) = issue["replacement"].as_str() {
                let mut applied = text.to_owned();
                applied.replace_range(start..end, edit);
                if demo && id == SPARSE_PAIR {
                    assert_eq!(applied, row["targets"][0], "{id}");
                } else {
                    assert_ne!(policy, "diagnostic-only", "{id}: {applied}");
                }
                assert!(
                    hit && row["targets"].as_array().unwrap().contains(&json!(applied)),
                    "{id}: {applied}"
                );
            }
        }
        assert!(
            hits == 1 || (hits == 0 && policy == "optional"),
            "{id}: {issues:?}"
        );
        detected += hits;
    }
    // Evaluate all valid alternatives, not just the canonical correction.
    for row in &rows {
        for target in row["targets"].as_array().unwrap() {
            if target != &row["input"] {
                let text = target.as_str().unwrap();
                let issues = check(&format!("target-{controls}"), text);
                if demo && row["id"] == SPARSE_PAIR && target == &row["targets"][1] {
                    assert!(
                        issues.len() <= 1
                            && issues.iter().all(|i| {
                                i["replacement"].is_null()
                                    && i["rule_id"]
                                        == "ru.grammar.relative_pronoun_antecedent_agreement_basic"
                            }),
                        "{text}: {issues:?}"
                    );
                    assert_eq!(fix(lexicon, text)["text"], text);
                } else {
                    assert!(issues.is_empty(), "{lexicon:?} {text}: {issues:?}");
                }
                controls += 1;
            }
        }
    }
    drop(stdin);
    assert!(child.wait().unwrap().success());
    assert_eq!((rows.len(), clean, required, controls), (60, 36, 7, 30));
    // A missing dictionary frame can justify abstention, not a wrong edit.
    assert!(
        detected >= if demo { 19 } else { 23 },
        "{lexicon:?}: {detected}"
    );
}

fn fix(lexicon: &Path, text: &str) -> Value {
    let mut child = cli("fix", lexicon)
        .args(["--quiet", "--format", "json"])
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
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn relative_roles_do_not_license_cross_clause_edits() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon");
    for name in ["demo_morph.tsv", "opencorpora.bincache"] {
        let lexicon = dir.join(name);
        let demo = name == "demo_morph.tsv";
        if !demo && !lexicon.exists() {
            continue;
        }
        let text =
            "Система, код которой проверил инженер, запустилась.\nИнженер проверил проекту.\n";
        let expected = text.replace("проекту.", "проект.");
        assert_eq!(fix(&lexicon, text)["text"], expected);
        assert_eq!(fix(&lexicon, &expected)["changed"], false);
        check_matrix(&lexicon, demo);
    }
}
