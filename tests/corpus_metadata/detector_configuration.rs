#[test]
fn rejects_malformed_ne_opposition_pairs() {
    for (name, pair, expected) in [
        ("missing-arrow", "правда->ложь", "expected `left=>right`"),
        ("empty-left", "=>ложь", "non-empty"),
        ("same-lemma", "правда=>правда", "distinct lemmas"),
    ] {
        let dir = temp_rules_dir(name);
        write_rules(
            &dir,
            &format!(
                r#"
version: 1
source_refs:
  - id: fixture_source
    title: Fixture source
rules:
  - id: ru.fixture.ne_opposition
    title: Opposition fixture
    domain: orthography
    level: advanced
    status: planned
    severity: warning
    source_refs: [fixture_source]
    requires: [tokenization, morphology, syntax]
    detector:
      kind: ne_opposition_basic
      oppositions: ["{pair}"]
      message: Fixture.
"#,
            ),
        );
        let err = load_error(&dir);
        assert!(err.contains(expected), "pair={pair} error={err}");
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn rejects_duplicate_ne_opposition_pairs_case_insensitively() {
    let dir = temp_rules_dir("duplicate-ne-opposition");
    write_rules(
        &dir,
        r#"
version: 1
source_refs:
  - id: fixture_source
    title: Fixture source
rules:
  - id: ru.fixture.ne_opposition
    title: Opposition fixture
    domain: orthography
    level: advanced
    status: planned
    severity: warning
    source_refs: [fixture_source]
    requires: [tokenization, morphology, syntax]
    detector:
      kind: ne_opposition_basic
      oppositions: ["правда=>ложь", "ПРАВДА=>ЛОЖЬ"]
      message: Fixture.
"#,
    );
    let err = load_error(&dir);
    assert!(err.contains("duplicate ne_opposition_basic pair"), "{err}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_reverse_duplicate_ne_opposition_pair() {
    let dir = temp_rules_dir("reverse-duplicate-ne-opposition");
    write_rules(
        &dir,
        r#"
version: 1
source_refs:
  - id: fixture_source
    title: Fixture source
rules:
  - id: ru.fixture.ne_opposition
    title: Opposition fixture
    domain: orthography
    level: advanced
    status: planned
    severity: warning
    source_refs: [fixture_source]
    requires: [tokenization, morphology, syntax]
    detector:
      kind: ne_opposition_basic
      oppositions: ["правда=>ложь", "ложь=>правда"]
      message: Fixture.
"#,
    );
    let err = load_error(&dir);
    assert!(err.contains("reverse direction"), "{err}");
    fs::remove_dir_all(dir).unwrap();
}
