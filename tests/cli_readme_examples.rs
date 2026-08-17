use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn readme_capability_examples_are_executable_in_bundled_demo_mode() {
    let cases = [
        (
            "Согласно важному приказа, встреча перенесена.",
            &["ru.grammar.preposition_nominal_group_government_basic"][..],
        ),
        (
            "Два новых дом стояли рядом.",
            &["ru.grammar.numeral_nominal_group_agreement_basic"][..],
        ),
        (
            "Красивый машина стояла рядом.",
            &["ru.grammar.nominal_group_modifier_agreement_basic"][..],
        ),
        (
            "Девочка пришёл.",
            &["ru.grammar.subject_predicate_agreement_basic"][..],
        ),
        (
            "Он говорит о задачу.",
            &["ru.grammar.verb_government_basic"][..],
        ),
        (
            "Из за дождя кое кто опоздал. Я то понял. Ну ка проверь.",
            &[
                "ru.orthography.compound_preposition_hyphen_seed",
                "ru.orthography.koe_indefinite_hyphen_seed",
                "ru.orthography.emphatic_to_particle_hyphen_seed",
                "ru.orthography.ka_particle_hyphen_seed",
            ][..],
        ),
        (
            "Он ушёл потому что устал. Конечно это риск.",
            &[
                "ru.punctuation.comma_before_subordinator_basic",
                "ru.punctuation.introductory_phrase_comma_basic",
            ][..],
        ),
        (
            "Мaма сказала: я незнаю, но надо учится.",
            &[
                "ru.orthography.mixed_alphabet_word",
                "ru.orthography.ne_common_confusables",
                "ru.orthography.tsya_tsya_context_heuristic",
            ][..],
        ),
        (
            "3D модель и API шлюз описаны в README.md.",
            &["ru.orthography.written_equivalents_complex_words"][..],
        ),
    ];

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let input = std::env::temp_dir().join(format!(
        "orthos-readme-examples-{}-{nonce}.txt",
        std::process::id()
    ));
    fs::write(
        &input,
        cases
            .iter()
            .map(|(text, _)| *text)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n",
    )
    .expect("write README examples");

    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/lexicon/demo_morph.tsv");
    let output = Command::new(env!("CARGO_BIN_EXE_orthos"))
        .args(["check-lines", "--profile", "strict", "--morph-lexicon"])
        .arg(&demo)
        .arg(&input)
        .output()
        .expect("run README examples");
    let _ = fs::remove_file(&input);

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = String::from_utf8(output.stdout).expect("UTF-8 JSONL");
    let rows = rows.lines().collect::<Vec<_>>();
    assert_eq!(rows.len(), cases.len());

    for ((text, expected_rule_ids), row) in cases.iter().zip(rows) {
        let issues: Vec<serde_json::Value> = serde_json::from_str(row).expect("issue JSON array");
        let actual = issues
            .iter()
            .filter_map(|issue| issue["rule_id"].as_str())
            .collect::<Vec<_>>();
        for expected in *expected_rule_ids {
            assert!(
                actual.contains(expected),
                "README example {text:?} no longer demonstrates {expected}; actual={actual:?}"
            );
        }
    }
}
