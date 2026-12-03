use std::io::Write;
use std::process::{Command, Stdio};

fn run_with_stdin(args: &[&str], input: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn demo() -> &'static str {
    concat!(env!("CARGO_MANIFEST_DIR"), "/data/lexicon/demo_morph.tsv")
}

fn assert_verified_fix(input: &str, expected: &str, rule_id: &str) {
    let output = run_with_stdin(
        &[
            "fix",
            "--no-config",
            "--profile",
            "strict",
            "--morph-lexicon",
            demo(),
            "--format",
            "json",
            "--quiet",
        ],
        input,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let payload: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(payload["text"], expected);
    assert_eq!(payload["changed"], true);
    assert!(
        payload["stage_fixes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|stage| {
                stage["applied"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|fix| fix["rule_id"] == rule_id)
            })
    );

    let recheck = run_with_stdin(
        &[
            "check",
            "--no-config",
            "--profile",
            "strict",
            "--morph-lexicon",
            demo(),
            "--rule-id",
            rule_id,
            "--format",
            "json",
        ],
        expected,
    );
    assert!(
        recheck.status.success(),
        "{}",
        String::from_utf8_lossy(&recheck.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&recheck.stdout).unwrap(),
        serde_json::json!([])
    );
}

#[test]
fn verified_fix_closure_handles_relative_and_participle_language_model_rules() {
    for (input, expected, rule_id) in [
        (
            "Книга прочитанная вчера, лежит на столе.\n",
            "Книга, прочитанная вчера, лежит на столе.\n",
            "ru.punctuation.comma_before_postpositive_participle_basic",
        ),
        (
            "Книга, прочитанная вчера лежит на столе.\n",
            "Книга, прочитанная вчера, лежит на столе.\n",
            "ru.punctuation.comma_after_postpositive_participle_basic",
        ),
        (
            "Книга, о которую говорили вчера, вышла снова.\n",
            "Книга, о которой говорили вчера, вышла снова.\n",
            "ru.grammar.relative_pronoun_case_role_basic",
        ),
        (
            "Книгу, прочитанную вчера студент вернул.\n",
            "Книгу, прочитанную вчера, студент вернул.\n",
            "ru.punctuation.comma_after_postpositive_participle_basic",
        ),
        (
            "Модуль, который управляет оператор.\n",
            "Модуль, которым управляет оператор.\n",
            "ru.grammar.relative_pronoun_case_role_basic",
        ),
        (
            "Сотрудник, которого помогает коллега.\n",
            "Сотрудник, которому помогает коллега.\n",
            "ru.grammar.relative_pronoun_case_role_basic",
        ),
        (
            "Непрочитанная до конца книга лежала на столе.\n",
            "Не прочитанная до конца книга лежала на столе.\n",
            "ru.orthography.ne_participle_dependent_word",
        ),
        (
            "Это неправда, а ложь.\n",
            "Это не правда, а ложь.\n",
            "ru.orthography.ne_opposition_nouns_adjectives_adverbs",
        ),
        (
            "Он говорил негромко, а тихо.\n",
            "Он говорил не громко, а тихо.\n",
            "ru.orthography.ne_opposition_nouns_adjectives_adverbs",
        ),
        (
            "Мальчик, студент и учитель пришёл.\n",
            "Мальчик, студент и учитель пришли.\n",
            "ru.grammar.subject_predicate_agreement_basic",
        ),
        (
            "Пятеро опытных женщин пришли.\n",
            "Пять опытных женщин пришли.\n",
            "ru.grammar.collective_feminine_noun_basic",
        ),
        (
            "Он де не знает.\n",
            "Он-де не знает.\n",
            "ru.orthography.de_particle_hyphen_basic",
        ),
        (
            "Он спросил «Готово?»\n",
            "Он спросил: «Готово?»\n",
            "ru.punctuation.direct_speech_colon_question_exclamation_basic",
        ),
        (
            "Москва столица России.\n",
            "Москва — столица России.\n",
            "ru.punctuation.dash_inanimate_proper_nominal_predicate_basic",
        ),
    ] {
        assert_verified_fix(input, expected, rule_id);
    }
}

#[test]
fn verified_fix_preserves_ambiguous_instrumental_relative_variants() {
    let rule = "ru.grammar.relative_pronoun_case_role_basic";
    let input = "Система, которую управляет оператор.\n";
    let output = run_with_stdin(
        &[
            "fix",
            "--no-config",
            "--profile",
            "strict",
            "--morph-lexicon",
            demo(),
            "--format",
            "json",
            "--quiet",
        ],
        input,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let payload: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(payload["text"], input);
    assert_eq!(payload["changed"], false);
    assert!(
        payload["skipped"]
            .as_array()
            .unwrap()
            .iter()
            .any(|fix| { fix["rule_id"] == rule && fix["reason"] == "missing_replacement" })
    );

    for valid in [
        "Система, которой управляет оператор.\n",
        "Система, которою управляет оператор.\n",
    ] {
        let output = run_with_stdin(
            &[
                "check",
                "--no-config",
                "--profile",
                "strict",
                "--morph-lexicon",
                demo(),
                "--rule-id",
                rule,
                "--format",
                "json",
            ],
            valid,
        );
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap(),
            serde_json::json!([]),
            "{valid}"
        );
    }
}
