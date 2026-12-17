//! For a full dictionary: cargo test --test cli_grammar_review_authority -- --ignored.
use serde_json::{Value, json};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn command(verb: &str, text: &str, cache: &Path, rule: &str, override_status: bool) -> String {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_orthos"));
    cmd.args([
        verb,
        "--profile",
        "chat",
        "--no-config",
        "--require-production",
        "--require-indexes",
        "--morph-lexicon",
    ])
    .arg(cache)
    .args(["--rule-id", rule]);
    if override_status {
        cmd.args(["--status", "implemented"]);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn chat_selection_does_not_grant_automatic_grammar_authority() {
    let path = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full OpenCorpora cache");
    let cache = Path::new(&path);
    for (rule, source, expected) in [
        (
            "ru.grammar.verb_government_basic",
            "Она оплатила за доставку.",
            "доставку",
        ),
        (
            "ru.grammar.relative_pronoun_case_role_basic",
            "Это зал, которым мы восхищаемся.",
            "которым",
        ),
    ] {
        for override_status in [false, true] {
            // check-jsonl forces a fresh analysis for the same input to ensure it
            // is a real diagnostic, not just a no-op produced by disabled rules.
            let relative = rule.contains("relative");
            let bad = if relative {
                source.replace("которым", "которого")
            } else {
                source.into()
            };
            let request = json!({"version": 1, "id": 7, "text": &bad}).to_string() + "\n";
            let result = command("check-jsonl", &request, cache, rule, override_status);
            let row: Value = serde_json::from_str(&result).unwrap();
            let issues = row["issues"]
                .as_array()
                .unwrap_or_else(|| panic!("{result}"));
            assert_eq!(issues.len(), 1, "{rule} {bad}: {result}");
            let issue = &issues[0];
            assert_eq!(issue["replacement"], expected, "{result}");
            assert!(
                issue["proof"]["facts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|fact| fact["key"] == "edit_policy" && fact["value"] == "review_only"),
                "{result}"
            );
            assert_eq!(command("fix", &bad, cache, rule, override_status), bad);
        }
    }
    let clean = "Мы руководили целую неделю.";
    let rule = "ru.grammar.verb_government_basic";
    for override_status in [false, true] {
        let request = json!({"version": 1, "id": 8, "text": clean}).to_string() + "\n";
        let observed = command("check-jsonl", &request, cache, rule, override_status);
        assert_eq!(
            serde_json::from_str::<Value>(&observed).unwrap()["issues"],
            json!([])
        );
        assert_eq!(command("fix", clean, cache, rule, override_status), clean);
    }
}
