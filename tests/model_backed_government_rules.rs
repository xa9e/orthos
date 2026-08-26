use orthos::{
    CheckOptions, Checker, Corpus, DebugOptions, DiagnosticProof, DiagnosticProofKind,
    MorphLexicon, Profile, VerbGovernmentFalsePositiveFixtureSet, VerbGovernmentFixtureSet,
    VerbGovernmentRegistry,
};
use pretty_assertions::assert_eq;
use std::path::PathBuf;

fn strict_options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

fn strict_debug_options() -> CheckOptions {
    let mut options = strict_options();
    options.debug = DebugOptions::enabled();
    options
}

fn checker_with_morph(tsv: &str) -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(tsv).with_curated_project_supplement();
    Checker::with_morph_lexicon(corpus, morph)
}

#[test]
fn verb_government_rule_uses_prepositional_valency_frames() {
    let morph = "говорит\tговорить\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite|aspect=impf\n\
                 задаче\tзадача\tNOUN\tgender=fem|number=sing|case=prep|animacy=inan\n\
                 задачу\tзадача\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n";
    let issues = checker_with_morph(morph)
        .check_with_options(
            "Он говорит о задаче. Он говорит о задачу.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();

    let verb_government = issues
        .iter()
        .filter(|issue| issue.rule_id == "ru.grammar.verb_government_basic")
        .collect::<Vec<_>>();
    assert_eq!(verb_government.len(), 1);
    assert!(verb_government[0].excerpt.contains("говорит о задачу"));
    assert_eq!(
        verb_government[0].replacement.as_deref(),
        Some("говорит о задаче")
    );
    let proof = verb_government[0].proof.as_ref().expect("government proof");
    assert_eq!(proof.kind(), DiagnosticProofKind::GovernmentConflict);
    assert!(
        proof
            .facts()
            .iter()
            .any(|fact| { fact.key == "model_lemma" && fact.value == "говорить" })
    );
    assert!(proof.facts().iter().any(|fact| {
        fact.key == "model_complement_kind" && fact.value == "PrepositionalObject"
    }));
    assert!(
        proof
            .facts()
            .iter()
            .any(|fact| { fact.key == "model_preposition" && fact.value == "о" })
    );
    assert!(proof.facts().iter().any(|fact| {
        fact.key == "model_source_id" && fact.value == "project.verb_government_seed"
    }));
}

#[test]
fn verb_government_rule_handles_dative_direct_object_seed() {
    let morph = "помогает\tпомогать\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite|aspect=impf\n\
                 проекту\tпроект\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n\
                 проектом\tпроект\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n";
    let issues = checker_with_morph(morph)
        .check_with_options(
            "Он помогает проекту. Он помогает проектом.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();

    let verb_government = issues
        .iter()
        .filter(|issue| issue.rule_id == "ru.grammar.verb_government_basic")
        .collect::<Vec<_>>();
    assert_eq!(verb_government.len(), 1);
    assert!(verb_government[0].excerpt.contains("помогает проектом"));
    assert_eq!(
        verb_government[0].replacement.as_deref(),
        Some("помогает проекту")
    );
}

const VERB_GOVERNMENT_FIXTURE_MORPH: &str =
    include_str!("../data/grammar/verb_government.fixture_morph.tsv");

fn assert_proof_fact(proof: &DiagnosticProof, key: &str, expected: &str) {
    assert!(
        proof
            .facts()
            .iter()
            .any(|fact| fact.key == key && fact.value == expected),
        "missing proof fact {key}={expected:?}; facts: {:?}",
        proof.facts()
    );
}

#[test]
fn verb_government_targets_prepositional_content_after_clear_recipient() {
    let issues = checker_with_morph(VERB_GOVERNMENT_FIXTURE_MORPH)
        .check_with_options("читать другу про мальчику", &strict_options())
        .unwrap()
        .into_issues()
        .into_iter()
        .filter(|issue| issue.rule_id == "ru.grammar.verb_government_basic")
        .collect::<Vec<_>>();

    assert_eq!(issues.len(), 1, "{issues:?}");
    let issue = &issues[0];
    assert!(issue.excerpt.contains("читать другу про мальчику"));
    let proof = issue.proof.as_ref().expect("verb-government proof");
    assert_eq!(proof.kind(), DiagnosticProofKind::GovernmentConflict);
    assert_proof_fact(proof, "model_lemma", "читать");
    assert_proof_fact(proof, "model_complement_kind", "PrepositionalObject");
    assert_proof_fact(proof, "model_preposition", "про");
    assert_proof_fact(proof, "model_source_id", "project.verb_government_seed");
}

#[test]
fn verb_government_seed_fixtures_are_enforced_by_checker() {
    let fixtures = VerbGovernmentFixtureSet::russian_seed();
    let registry = VerbGovernmentRegistry::russian_seed();
    let checker = checker_with_morph(VERB_GOVERNMENT_FIXTURE_MORPH);

    for fixture in fixtures.fixtures() {
        let entry = registry
            .lookup(&fixture.key.lemma)
            .iter()
            .find(|entry| {
                entry.complement_kind == fixture.key.complement_kind
                    && entry.preposition == fixture.key.preposition
            })
            .expect("fixture must resolve to seed entry");
        let source_id = entry
            .source_id
            .as_ref()
            .expect("built-in verb government entry source id")
            .as_str();
        let expected_rule_id = match source_id {
            "project.verb_government_seed" => "ru.grammar.verb_government_basic",
            "project.verb_government_expanded" => "ru.grammar.verb_government_expanded",
            other => panic!("unexpected verb government source id: {other}"),
        };
        let valid_issues = checker
            .check_with_options(&fixture.valid_text, &strict_options())
            .unwrap()
            .into_issues()
            .into_iter()
            .filter(|issue| issue.rule_id == expected_rule_id)
            .collect::<Vec<_>>();
        assert!(
            valid_issues.is_empty(),
            "valid verb-government fixture should not trigger {:?}: {:?}",
            fixture,
            valid_issues
        );

        let government_issues = checker
            .check_with_options(&fixture.invalid_text, &strict_options())
            .unwrap()
            .into_issues()
            .into_iter()
            .filter(|issue| {
                issue.rule_id == "ru.grammar.verb_government_basic"
                    || issue.rule_id == "ru.grammar.verb_government_expanded"
            })
            .collect::<Vec<_>>();
        assert_eq!(
            government_issues.len(),
            1,
            "invalid verb-government fixture should trigger exactly one partitioned rule: {:?}; got {:?}",
            fixture,
            government_issues
        );
        let issue = &government_issues[0];
        assert_eq!(issue.rule_id, expected_rule_id);
        if expected_rule_id == "ru.grammar.verb_government_expanded" {
            assert!(
                issue.replacement.is_none(),
                "expanded medium-confidence government diagnostics must not autofix: {:?}",
                fixture
            );
        }
        assert!(issue.excerpt.contains(&fixture.invalid_excerpt));
        let proof = issue.proof.as_ref().expect("verb-government proof");
        assert_eq!(proof.kind(), DiagnosticProofKind::GovernmentConflict);
        assert_proof_fact(proof, "model_lemma", &fixture.key.lemma);
        assert_proof_fact(
            proof,
            "model_complement_kind",
            &format!("{:?}", fixture.key.complement_kind),
        );
        if let Some(preposition) = &fixture.key.preposition {
            assert_proof_fact(proof, "model_preposition", preposition);
        }
        assert_proof_fact(proof, "model_source_id", source_id);
    }
}

#[test]
fn expanded_verb_government_preserves_normative_accusative_alternative() {
    let checker = checker_with_morph(VERB_GOVERNMENT_FIXTURE_MORPH);
    let issues = checker
        .check_with_options("требовать проект", &strict_options())
        .unwrap()
        .into_issues();
    assert!(
        issues
            .iter()
            .all(|issue| issue.rule_id != "ru.grammar.verb_government_expanded"),
        "accusative object is normative for требовать: {issues:?}"
    );
}

#[test]
fn verb_government_false_positive_fixtures_do_not_emit_issues() {
    let fixtures = VerbGovernmentFalsePositiveFixtureSet::russian_seed();
    let checker = checker_with_morph(VERB_GOVERNMENT_FIXTURE_MORPH);

    for fixture in fixtures.fixtures() {
        let result = checker
            .check_with_options(&fixture.text, &strict_debug_options())
            .unwrap();
        let verb_government_issues = result
            .issues()
            .iter()
            .filter(|issue| {
                issue.rule_id == "ru.grammar.verb_government_basic"
                    || issue.rule_id == "ru.grammar.verb_government_expanded"
            })
            .collect::<Vec<_>>();
        assert!(
            verb_government_issues.is_empty(),
            "false-positive fixture must not emit verb-government issue: {:?}; got {:?}",
            fixture,
            verb_government_issues
        );

        let Some(expected_blocker) = &fixture.expected_blocker else {
            continue;
        };
        let debug = result.debug.as_ref().expect("debug report");
        let fact_store = debug
            .analysis
            .fact_store
            .as_ref()
            .expect("fact store snapshot");
        if let Some(frame) = fact_store.government_frames.iter().find(|frame| {
            frame.model_ref.as_ref().is_some_and(|model_ref| {
                model_ref.lemma == fixture.key.lemma
                    && model_ref.complement_kind == Some(fixture.key.complement_kind)
                    && model_ref.preposition.as_deref() == fixture.key.preposition.as_deref()
            })
        }) {
            assert!(
                frame
                    .blockers
                    .iter()
                    .any(|blocker| blocker == expected_blocker),
                "fixture {:?} expected blocker {expected_blocker}, got {:?}",
                fixture,
                frame.blockers
            );
            assert!(!frame.conflict, "blocked frame must not be actionable");
        }
    }
}
