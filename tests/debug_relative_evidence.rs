use orthos::{
    CheckOptions, Checker, Corpus, DebugOptions, ExecutionStrategy, MorphLexicon, Profile,
};
use std::path::PathBuf;

const OBJECT: &str = "Сервер и клиент, код которых инженер проверил, работают.";
const SUBJECT: &str = "Сервер и клиент, адреса которых изменились, работают.";
const CONFLICT: &str = "Система описывает параметры, для которого новая версия работает.";
const BASIC: &str = "ru.grammar.relative_pronoun_antecedent_agreement_basic";

fn checker() -> Checker {
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let lexicon = MorphLexicon::parse_tsv(concat!(
        "сервер\tсервер\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        "и\tи\tCONJ\tindecl\n",
        "клиент\tклиент\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        "код\tкод\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        "код\tкод\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n",
        "адреса\tадрес\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n",
        "которых\tкоторый\tADJ\tnumber=plur|case=gen|adj_form=full\n",
        "которых\tкоторый\tADJ\tnumber=plur|case=acc|animacy=anim|adj_form=full\n",
        "инженер\tинженер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        "проверил\tпроверить\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|tran\n",
        "проверили\tпроверить\tVERB\tnumber=plur|tense=past|verb_form=finite|tran\n",
        "изменились\tизмениться\tVERB\tnumber=plur|tense=past|verb_form=finite|intr\n",
        "работают\tработать\tVERB\tnumber=plur|person=3|verb_form=finite|intr\n",
        "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        "описывает\tописывать\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite|tran\n",
        "параметры\tпараметр\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n",
        "параметры\tпараметр\tNOUN\tgender=masc|number=plur|case=acc|animacy=inan\n",
        "для\tдля\tPREP\tindecl\n",
        "которого\tкоторый\tADJ\tgender=masc|number=sing|case=gen|adj_form=full\n",
        "новая\tновый\tADJ\tgender=fem|number=sing|case=nom|adj_form=full\n",
        "версия\tверсия\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        "работает\tработать\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite|intr\n",
    ));
    Checker::with_morph_lexicon(corpus, lexicon)
}

fn options() -> CheckOptions {
    let mut opts = CheckOptions::default();
    opts.rule_filter.profile = Profile::Strict;
    opts.debug = DebugOptions::enabled();
    opts.debug.include_language_model = false;
    opts.debug.include_morphology = false;
    opts
}

#[test]
fn reports_and_proofs_do_not_depend_on_whether_relative_evidence_is_requested() {
    let checker = checker();
    let text = format!("{OBJECT} {CONFLICT} {SUBJECT}");
    let mut opts = options();
    let serial = checker.check_with_options(&text, &opts).unwrap();
    let issue = serial
        .issues()
        .iter()
        .find(|issue| issue.rule_id == BASIC)
        .unwrap();
    assert!(issue.replacement.is_none());
    assert_eq!(
        issue.proof.as_ref().unwrap().conflict().unwrap().kind,
        "RelativePronounAntecedentAlternatives"
    );
    opts.execution_strategy = ExecutionStrategy::DeterministicParallel;
    let parallel = checker.check_with_options(&text, &opts).unwrap();
    assert_eq!(serial.issues(), parallel.issues());

    let serial_facts = serial
        .debug
        .as_ref()
        .unwrap()
        .analysis
        .fact_store
        .as_ref()
        .unwrap();
    let parallel_facts = parallel.debug.unwrap().analysis.fact_store.unwrap();
    assert_eq!(
        serial_facts.fronted_relatives,
        parallel_facts.fronted_relatives
    );
    assert_eq!(
        serial_facts.relative_alternative_conflicts,
        parallel_facts.relative_alternative_conflicts
    );

    opts.debug.include_fact_store = false;
    let reduced = checker.check_with_options(&text, &opts).unwrap();
    assert!(
        reduced
            .debug
            .as_ref()
            .unwrap()
            .analysis
            .fact_store
            .is_none()
    );
    assert_eq!(serial.issues(), reduced.issues());

    opts.debug = DebugOptions::default();
    let plain = checker.check_with_options(&text, &opts).unwrap();
    assert!(plain.debug.is_none());
    assert_eq!(serial.issues(), plain.issues());
}

#[test]
fn two_refutations_match_the_proof_without_selecting_an_antecedent() {
    let checker = checker();
    let result = checker.check_with_options(CONFLICT, &options()).unwrap();
    let issue = result.issues().iter().find(|i| i.rule_id == BASIC).unwrap();
    let proof = issue.proof.as_ref().unwrap();
    let conflict = proof.conflict().unwrap();
    let analysis = &result.debug.as_ref().unwrap().analysis;
    let facts = analysis.fact_store.as_ref().unwrap();
    let [entry] = facts.relative_alternative_conflicts.as_slice() else {
        panic!("{:?}", facts.relative_alternative_conflicts);
    };
    let token = |index: usize| &analysis.tokens[index];
    assert_eq!(entry.span, issue.span);
    assert_eq!(entry.span, conflict.span);
    assert_eq!(token(entry.preposition_token).text, "для");
    assert_eq!(entry.expected_case, orthos::Case::Genitive);
    assert_eq!(token(entry.relative_token).text, "которого");
    assert_eq!(token(entry.main_predicate_token).text, "описывает");
    assert_eq!(token(entry.relative_predicate_token).text, "работает");
    assert!(
        !facts
            .nominal_attachments
            .iter()
            .any(|e| e.dependent_token == entry.relative_token)
    );
    let mut expected = Vec::new();
    let mut observed = Vec::new();
    for (candidate, noun, feature) in [
        (&entry.alternatives[0], "Система", "Gender"),
        (&entry.alternatives[1], "параметры", "Number"),
    ] {
        let head = token(candidate.candidate_token);
        assert_eq!(head.text, noun);
        assert!(
            proof
                .facts()
                .iter()
                .any(|fact| fact.key == "antecedent_alternative_conflict"
                    && fact.span == Some(head.span))
        );
        // Syncretic "которого" can refute one feminine head twice:
        // retain both comparisons here; the proof deduplicates its summary.
        assert!(!candidate.conflicts.is_empty());
        for pair in &candidate.conflicts {
            assert_eq!(pair.feature, feature);
            expected.push(format!("{noun}: {}", pair.expected));
            observed.push(pair.observed.clone());
        }
    }
    expected.sort();
    expected.dedup();
    observed.sort();
    observed.dedup();
    assert_eq!(expected, conflict.expected);
    assert_eq!(observed, conflict.observed);
    assert!(issue.replacement.is_none());

    // A compatible candidate cancels the unanimous conflict.
    let clean = CONFLICT.replace("которого", "которых");
    let clean = checker.check_with_options(&clean, &options()).unwrap();
    assert!(
        clean
            .debug
            .unwrap()
            .analysis
            .fact_store
            .unwrap()
            .relative_alternative_conflicts
            .is_empty()
    );
}

#[test]
fn fronted_role_does_not_choose_the_antecedent_or_prune_the_genitive() {
    use orthos::Case::{Accusative, Genitive};

    let checker = checker();
    let text = format!(
        "{OBJECT} {SUBJECT} Система описывает параметры, код которых инженер проверил. \
         Сервер и клиент, код которых проверили, работают."
    );
    let result = checker.check_with_options(&text, &options()).unwrap();
    let analysis = result.debug.unwrap().analysis;
    let facts = analysis.fact_store.unwrap();
    let [object, subject, ambiguous_head, implicit] = facts.fronted_relatives.as_slice() else {
        panic!("{:?}", facts.fronted_relatives);
    };
    let token = |index: usize| &analysis.tokens[index].text;
    assert_eq!(object.front_role, "direct_object");
    assert_eq!(token(object.comma_token), ",");
    assert_eq!(token(object.front_token), "код");
    assert_eq!(token(object.subject_token.unwrap()), "инженер");
    assert_eq!(token(object.predicate_token), "проверил");
    assert!(object.retained_cases.contains(&Genitive));
    assert!(object.retained_cases.contains(&Accusative));
    assert_eq!(object.attachment_cases, [Genitive]);
    assert_eq!(subject.front_role, "subject");
    assert_eq!(subject.subject_token, Some(subject.front_token));
    assert_eq!(token(subject.front_token), "адреса");
    assert_eq!(token(subject.predicate_token), "изменились");
    assert_eq!(implicit.front_role, "unresolved");
    assert!(implicit.subject_token.is_none());
    for fronted in [object, subject, implicit] {
        assert_eq!(token(fronted.relative_token), "которых");
        assert!(fronted.retained_cases.contains(&Genitive));
        let edge = fronted.attachment.as_ref().unwrap();
        assert_eq!(edge.dependent_token, fronted.relative_token);
        assert_eq!(token(edge.head_token), "клиент");
        assert_eq!(edge.source, "Additive");
        assert_eq!(edge.decision, "Accept");
        assert!(
            !facts
                .nominal_attachments
                .iter()
                .any(|e| e.dependent_token == fronted.relative_token)
        );
    }
    // The same direct-object role survives *without* a unique antecedent.
    assert_eq!(ambiguous_head.front_role, object.front_role);
    assert_eq!(ambiguous_head.retained_cases, object.retained_cases);
    assert!(ambiguous_head.attachment.is_none());
    assert!(ambiguous_head.attachment_cases.is_empty());
}

#[test]
fn v20_lists_are_independently_bounded_and_optional_even_without_token_dumps() {
    let checker = checker();
    let text = format!("{OBJECT} {CONFLICT} {SUBJECT} {CONFLICT}");
    let mut opts = options();
    opts.debug.include_tokens = false;
    opts.debug.limits.max_fact_items = 1;
    let result = checker.check_with_options(&text, &opts).unwrap();
    let debug = result.debug.as_ref().unwrap();
    assert_eq!(debug.schema_version, 20);
    let mut old = serde_json::to_value(debug).unwrap();
    let object = old["analysis"]["fact_store"].as_object_mut().unwrap();
    let names = ["fronted_relatives", "relative_alternative_conflicts"];
    for key in names {
        let entries = object.remove(key).unwrap();
        assert_eq!(entries.as_array().unwrap().len(), 1);
        assert!(entries.to_string().is_ascii());
    }
    let old: orthos::DebugReport = serde_json::from_value(old).unwrap();
    let facts = old.analysis.fact_store.unwrap();
    assert!(facts.fronted_relatives.is_empty());
    assert!(facts.relative_alternative_conflicts.is_empty());

    opts.debug.limits.max_fact_items = 0;
    let hidden = checker.check_with_options(&text, &opts).unwrap();
    assert_eq!(hidden.issues(), result.issues());
    let json = serde_json::to_value(hidden.debug.unwrap().analysis.fact_store.unwrap()).unwrap();
    assert!(names.iter().all(|key| json.get(key).is_none()));
}

#[test]
fn a_fronted_diagnostic_cites_the_exact_role_witness_that_licensed_its_edge() {
    let text = "Система, код которых инженер проверил.";
    let result = checker().check_with_options(text, &options()).unwrap();
    let analysis = &result.debug.as_ref().unwrap().analysis;
    let facts = analysis.fact_store.as_ref().unwrap();
    let witness = &facts.fronted_relatives[0];
    let edge = witness.attachment.as_ref().unwrap();
    let issue = result
        .issues()
        .iter()
        .find(|i| i.rule_id == "ru.grammar.relative_pronoun_antecedent_agreement_expanded")
        .unwrap();
    assert_eq!(issue.span, edge.span);
    let proof = issue.proof.as_ref().unwrap();
    for (key, value, index) in [
        ("relative_role", "fronted_genitive", witness.relative_token),
        (
            "fronted_nominal_role",
            witness.front_role.as_str(),
            witness.front_token,
        ),
        ("relative_predicate", "проверил", witness.predicate_token),
    ] {
        assert!(proof.facts().iter().any(|fact| fact.key == key
            && fact.value == value
            && fact.span == Some(analysis.tokens[index].span)));
    }
}
