const ADJECTIVE_GOVERNMENT_FIXTURE_MORPH: &str =
    include_str!("../../data/grammar/adjective_government.fixture_morph.tsv");

#[test]
fn adjective_government_seed_fixtures_are_enforced_by_checker() {
    let fixtures = AdjectiveGovernmentFixtureSet::russian_seed();
    let registry = AdjectiveGovernmentRegistry::russian_seed();
    assert!(
        fixtures.missing_registry_entries(&registry).is_empty(),
        "every adjective-government seed frame needs a fixture"
    );
    assert!(
        fixtures.unknown_fixture_entries(&registry).is_empty(),
        "every adjective-government fixture must correspond to a seed frame"
    );
    assert_eq!(fixtures.fixtures().len(), registry.entries().len());

    let checker = checker_with_morph(ADJECTIVE_GOVERNMENT_FIXTURE_MORPH);
    let mut options = strict_options();
    const LEGACY_RULE_ID: &str = "ru.grammar.short_adjective_government";
    const EXPANDED_RULE_ID: &str = "ru.grammar.adjective_government_expanded";
    options.rule_filter.include_rule_ids = std::collections::BTreeSet::from([
        orthos::RuleId::new(LEGACY_RULE_ID).unwrap(),
        orthos::RuleId::new(EXPANDED_RULE_ID).unwrap(),
    ]);
    for fixture in fixtures.fixtures() {
        let entry = registry
            .lookup(fixture.key.lemma())
            .iter()
            .find(|entry| entry.key() == fixture.key)
            .expect("fixture must resolve to adjective-government entry");
        let source_id = entry
            .source_id()
            .expect("built-in adjective-government entry must have source id")
            .as_str();
        let expected_rule_id = match source_id {
            "project.adjective_government_seed" => LEGACY_RULE_ID,
            "project.adjective_government_expanded_seed" => EXPANDED_RULE_ID,
            other => panic!("unexpected adjective-government source id: {other}"),
        };

        let valid = checker
            .check_with_options(&fixture.valid_text, &options)
            .unwrap()
            .into_issues()
            .into_iter()
            .filter(|issue| issue.rule_id == LEGACY_RULE_ID || issue.rule_id == EXPANDED_RULE_ID)
            .collect::<Vec<_>>();
        assert!(
            valid.is_empty(),
            "valid adjective-government fixture must stay silent: {:?}; got {:?}",
            fixture,
            valid
        );

        let invalid = checker
            .check_with_options(&fixture.invalid_text, &options)
            .unwrap()
            .into_issues()
            .into_iter()
            .filter(|issue| issue.rule_id == LEGACY_RULE_ID || issue.rule_id == EXPANDED_RULE_ID)
            .collect::<Vec<_>>();
        assert_eq!(
            invalid.len(),
            1,
            "invalid adjective-government fixture should trigger exactly once: {:?}; got {:?}",
            fixture,
            invalid
        );
        let issue = &invalid[0];
        assert_eq!(issue.rule_id, expected_rule_id);
        assert!(issue.excerpt.contains(&fixture.invalid_excerpt));
        let proof = issue.proof.as_ref().expect("adjective-government proof");
        assert_eq!(proof.kind(), DiagnosticProofKind::GovernmentConflict);
        assert_proof_fact(proof, "model_lemma", fixture.key.lemma());
        assert_proof_fact(
            proof,
            "model_adjective_complement_kind",
            match fixture.key.complement_kind() {
                orthos::AdjectiveGovernmentComplementKind::DirectObject => "DirectObject",
                orthos::AdjectiveGovernmentComplementKind::PrepositionalObject => {
                    "PrepositionalObject"
                }
            },
        );
        if let Some(preposition) = fixture.key.preposition() {
            assert_proof_fact(proof, "model_preposition", preposition);
        }
        assert_proof_fact(proof, "model_source_id", source_id);
    }
}
