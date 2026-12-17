//! ORTHOS_TEST_PRODUCTION_CACHE=/path/opencorpora.bincache \
//! cargo test --test cli_predicate_role_safety -- --ignored
use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};

const RULE: &str = "ru.grammar.subject_predicate_agreement_basic";

fn run(operation: &str, profile: &str, supplement: bool, input: &str) -> Vec<u8> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
    command
        .args([
            operation,
            "--no-config",
            "--profile",
            profile,
            "--require-production",
            "--require-indexes",
            "--morph-lexicon",
        ])
        .arg(std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full cache path"));
    if !supplement {
        command.arg("--no-curated-morph-supplement");
    }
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
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

enum Expect {
    Clean,
    Review,
    Replace(&'static str),
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn predicate_roles_survive_profile_and_dictionary_changes() {
    use Expect::*;
    let cases = [
        ("Уверенности не было ни в прогнозе, ни в расписании.", Clean),
        ("Надежды не будет.", Clean),
        ("Помощи не было.", Clean),
        ("Дороги не было видно.", Clean),
        ("Ты вряд ли успеешь на поезд.", Clean),
        ("Вы едва ли получите ответ.", Clean),
        ("Едва ли придёшь.", Clean),
        ("ВРЯД ЛИ БУДУ.", Clean),
        ("Ты куда пропал?", Clean),
        ("Вы это уже видели?", Clean),
        ("Ли пришёл.", Clean),
        ("На стене появились яркие пятна.", Clean),
        ("На стене появились яркие пятно от проектора.", Review),
        ("Вчера появились новые пятно.", Review),
        ("Маленькие дерево росли медленно.", Review),
        (
            "На стене появились яркое пятно.",
            Replace("появилось яркое пятно"),
        ),
        ("Ли буду на встрече.", Replace("Ли будет")),
        ("Вчера Ли буду на встрече.", Replace("Ли будет")),
        ("Ты вряд ли успеете вовремя.", Replace("Ты вряд ли успеешь")),
        (
            "Мы навряд ли успеешь на поезд.",
            Replace("Мы навряд ли успеем"),
        ),
        ("Новые встречи не было долгими.", Replace("встречи не были")),
        ("Встречи не было назначены.", Replace("Встречи не были")),
        ("Мы не было готовы.", Replace("Мы не были")),
        ("Серж не было очень богат.", Replace("Серж не был")),
        (
            "Старые газеты не будет лежать на столе.",
            Replace("газеты не будут"),
        ),
    ];
    let input = cases
        .iter()
        .map(|(text, _)| *text)
        .collect::<Vec<_>>()
        .join("\n");
    for profile in ["chat", "default", "strict"] {
        for supplement in [false, true] {
            let output = run("check-lines", profile, supplement, &input);
            let rows = std::str::from_utf8(&output).unwrap().lines();
            assert_eq!(rows.clone().count(), cases.len());
            for ((text, expected), row) in cases.iter().zip(rows) {
                let issues: Vec<Value> = serde_json::from_str(row).unwrap();
                let mut predicates = issues.iter().filter(|issue| issue["rule_id"] == RULE);
                let context = format!("{profile}, supplement={supplement}: {text}: {row}");
                match expected {
                    Clean => assert!(issues.is_empty(), "{context}"),
                    Review => {
                        assert!(predicates.next().is_some(), "{context}");
                        assert!(
                            issues.iter().all(|i| i["replacement"].is_null()),
                            "{context}"
                        );
                    }
                    Replace(replacement) => {
                        assert_eq!(
                            predicates.next().and_then(|i| i["replacement"].as_str()),
                            Some(*replacement),
                            "{context}"
                        );
                    }
                }
                assert!(predicates.next().is_none(), "{context}");
            }
        }
    }
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn fix_keeps_ambiguous_spans_and_applies_the_two_proven_edits_once() {
    let prefix = "Уверенности не было ни в прогнозе, ни в расписании. Ты вряд ли успеешь на поезд. На стене появились яркие пятно.";
    let original = format!("{prefix} Ты вряд ли успеете вовремя. Ли буду на встрече.");
    let expected = format!("{prefix} Ты вряд ли успеешь вовремя. Ли будет на встрече.");
    for profile in ["chat", "strict"] {
        for (input, count) in [(&original, 2), (&expected, 0)] {
            let result: Value = serde_json::from_slice(&run("fix", profile, true, input)).unwrap();
            assert_eq!(result["text"], expected, "{profile}: {result}");
            assert_eq!(result["applied_fixes"], count, "{profile}: {result}");
        }
    }
}
