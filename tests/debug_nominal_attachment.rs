use orthos::{
    Case, CheckOptions, Checker, Corpus, DebugOptions, DebugReport, ExecutionStrategy,
    MorphCompatibility, MorphLexicon, Profile,
};
use std::path::PathBuf;

const ADDITIVE: &str = "Сервер и клиент, которые работают.";
const DISJUNCTIVE: &str = "Сервер или клиент, которые работают.";
const SHARED: &str = "Основной и резервный сервер, работающие вместе.";
const MISMATCH: &str = "Сервер, которые работают.";
const REL: &str = "ru.grammar.relative_pronoun_antecedent_agreement_basic";

fn checker() -> Checker {
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let morph = MorphLexicon::parse_tsv(concat!(
        "сервер\tсервер\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        "клиент\tклиент\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        "основной\tосновной\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "резервный\tрезервный\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "и\tи\tCONJ\tindecl\n",
        "или\tили\tCONJ\tindecl\n",
        "которые\tкоторый\tADJ\tnumber=plur|case=nom|adj_form=full\n",
        "который\tкоторый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "работают\tработать\tVERB\tnumber=plur|person=3|verb_form=finite|intr\n",
        "работающие\tработать\tPRTF\tnumber=plur|case=nom|adj_form=full\n",
        "вместе\tвместе\tADVB\tindecl\n",
    ));
    Checker::with_morph_lexicon(corpus, morph)
}

fn options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options.debug = DebugOptions::enabled();
    options.debug.include_language_model = false;
    options.debug.include_morphology = false;
    options
}

#[test]
fn evidence_distinguishes_group_support_from_ambiguity_without_changing_the_lexical_check() {
    let checker = checker();
    for (text, kind, source, decision, reason, head, dependent) in [
        (
            ADDITIVE,
            "RelativePronounAntecedent",
            "Additive",
            "Accept",
            "CompatibleGroup",
            "клиент",
            "которые",
        ),
        (
            DISJUNCTIVE,
            "RelativePronounAntecedent",
            "Disjunctive",
            "Abstain",
            "AmbiguousGroup",
            "клиент",
            "которые",
        ),
        (
            SHARED,
            "PostpositiveParticipleHead",
            "SharedHead",
            "Accept",
            "CompatibleGroup",
            "сервер",
            "работающие",
        ),
    ] {
        let result = checker.check_with_options(text, &options()).unwrap();
        assert!(
            !result
                .issues()
                .iter()
                .any(|i| i.rule_id == REL || i.rule_id == "ru.grammar.participle_agreement")
        );
        let analysis = result.debug.unwrap().analysis;
        let facts = analysis.fact_store.unwrap();
        let [reference] = facts.nominal_references.as_slice() else {
            panic!("{text}: {:?}", facts.nominal_references);
        };
        let [edge] = facts.nominal_attachments.as_slice() else {
            panic!("{text}: {:?}", facts.nominal_attachments);
        };
        assert_eq!(reference.kind, source);
        assert_eq!(reference.head_token, edge.head_token);
        assert_eq!(reference.shared_cases, [Case::Nominative]);
        assert_eq!(reference.member_count, reference.member_tokens.len());
        assert_eq!(reference.connector_count, 1);
        assert_eq!(
            analysis.tokens[reference.connector_tokens[0]].text,
            if text == DISJUNCTIVE { "или" } else { "и" }
        );
        assert_eq!(analysis.tokens[edge.head_token].text, head);
        assert_eq!(analysis.tokens[edge.dependent_token].text, dependent);
        assert_eq!(
            &text[edge.span.start..edge.span.end],
            format!("{head}, {dependent}")
        );
        assert_eq!(edge.kind, kind);
        assert_eq!(edge.lexical_compatibility, MorphCompatibility::Incompatible);
        assert_eq!(edge.alternatives, 1);
        assert_eq!(edge.source, source);
        assert_eq!(edge.decision, decision);
        assert_eq!(edge.reason, reason);
    }
}

#[test]
fn traces_are_bounded_and_optional_in_v20() {
    let checker = checker();
    let text = format!("{ADDITIVE} {SHARED}");
    let mut opts = options();
    opts.debug.limits.max_fact_items = 1;
    opts.debug.limits.max_tokens = 1;
    let debug = checker
        .check_with_options(&text, &opts)
        .unwrap()
        .debug
        .unwrap();
    assert_eq!(debug.schema_version, 20);
    let facts = debug.analysis.fact_store.as_ref().unwrap();
    assert_eq!(facts.nominal_attachments.len(), 1);
    assert_eq!(facts.nominal_references.len(), 1);
    assert_eq!(facts.nominal_references[0].kind, "Additive");
    assert_eq!(facts.nominal_references[0].member_count, 2);
    assert_eq!(facts.nominal_references[0].member_tokens.len(), 1);

    let mut old = serde_json::to_value(&debug).unwrap();
    let object = old["analysis"]["fact_store"].as_object_mut().unwrap();
    assert!(object.remove("nominal_references").is_some());
    assert!(object.remove("nominal_attachments").is_some());
    let old: DebugReport = serde_json::from_value(old).unwrap();
    let facts = old.analysis.fact_store.unwrap();
    assert!(facts.nominal_attachments.is_empty() && facts.nominal_references.is_empty());

    opts.debug.limits.max_fact_items = 0;
    let debug = checker
        .check_with_options(&text, &opts)
        .unwrap()
        .debug
        .unwrap();
    let snapshot = serde_json::to_value(debug.analysis.fact_store.unwrap()).unwrap();
    assert!(snapshot.get("nominal_attachments").is_none());
    assert!(snapshot.get("nominal_references").is_none());
}

#[test]
fn tracing_and_parallel_execution_preserve_issue_proofs_and_stable_order() {
    let checker = checker();
    let text = format!("{SHARED} {MISMATCH} {ADDITIVE}");
    let mut opts = options();
    let serial = checker.check_with_options(&text, &opts).unwrap();
    let facts = serial
        .debug
        .as_ref()
        .unwrap()
        .analysis
        .fact_store
        .as_ref()
        .unwrap();
    assert_eq!(facts.nominal_attachments.len(), 3);
    assert_eq!(facts.nominal_references.len(), 2);
    let conflict = facts
        .nominal_attachments
        .iter()
        .find(|e| e.alternatives == 0)
        .unwrap();
    assert_eq!(conflict.source, "Lexical");
    assert!(matches!(
        conflict.decision.as_str(),
        "ReportAndRepair" | "ReportOnly"
    ));
    assert!(
        serial
            .issues()
            .iter()
            .any(|i| i.rule_id == REL && i.proof.is_some())
    );

    opts.execution_strategy = ExecutionStrategy::DeterministicParallel;
    let parallel = checker.check_with_options(&text, &opts).unwrap();
    assert_eq!(serial.issues(), parallel.issues());
    let traced = parallel.debug.unwrap().analysis.fact_store.unwrap();
    assert_eq!(traced.nominal_references, facts.nominal_references);
    assert_eq!(traced.nominal_attachments, facts.nominal_attachments);

    opts.debug.include_fact_store = false;
    let reduced = checker.check_with_options(&text, &opts).unwrap();
    assert_eq!(serial.issues(), reduced.issues());
    assert!(reduced.debug.unwrap().analysis.fact_store.is_none());
    opts.debug = DebugOptions::default();
    let ordinary = checker.check_with_options(&text, &opts).unwrap();
    assert_eq!(serial.issues(), ordinary.issues());
    assert!(ordinary.debug.is_none());
}
