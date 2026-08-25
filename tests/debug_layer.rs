use orthos::{CheckOptions, Checker, Corpus, DebugOptions, MorphLexicon, Profile};
use pretty_assertions::assert_eq;
use std::path::PathBuf;

fn checker_with_morph(tsv: &str) -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    Checker::with_morph_lexicon(corpus, MorphLexicon::parse_tsv(tsv))
}

fn strict_options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

#[test]
fn debug_report_is_absent_by_default() {
    let result = checker_with_morph("проекту\tпроект\tNOUN\tgender=masc|number=sing|case=dat\n")
        .check_with_options("проекту", &strict_options())
        .unwrap();

    assert!(result.debug.is_none());
}

#[test]
fn debug_report_exposes_language_model_inventory_and_fact_store_frames() {
    let morph = "говорит\tговорить\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite|aspect=impf\n\
                 задачу\tзадача\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n";
    let mut options = strict_options();
    options.debug = DebugOptions::enabled();
    let result = checker_with_morph(morph)
        .check_with_options("Он говорит о задачу.", &options)
        .unwrap();
    let debug = result.debug.as_ref().expect("debug report");

    assert_eq!(debug.schema_version, 20);
    assert!(debug.analysis.summary_after.fact_store_cached);
    let verb_government_inventory = &debug
        .language_model
        .as_ref()
        .expect("language model snapshot")
        .verb_government;
    assert_eq!(
        verb_government_inventory.entry_count,
        verb_government_inventory.fixture_count
    );
    assert!(verb_government_inventory.false_positive_fixture_count > 0);
    assert!(verb_government_inventory.entries_without_fixture.is_empty());
    assert!(
        verb_government_inventory
            .entries
            .iter()
            .any(|entry| entry.lemma == "говорить" && entry.preposition.as_deref() == Some("о"))
    );

    let language_model = debug
        .language_model
        .as_ref()
        .expect("language model snapshot");
    assert_eq!(language_model.adjective_government.entry_count, 18);
    assert!(
        language_model
            .adjective_government
            .entries
            .iter()
            .any(|entry| entry.lemma == "равноценный")
    );
    assert_eq!(language_model.distributive_periods.entry_count, 1);
    assert!(
        language_model
            .distributive_periods
            .entries
            .iter()
            .any(|entry| entry.determiner_lemma == "каждый" && entry.period_lemma == "полгода")
    );
    assert_eq!(language_model.partitive_quantifiers.entry_count, 1);
    assert!(
        language_model
            .partitive_quantifiers
            .entries
            .iter()
            .any(|entry| entry.lemma == "большинство")
    );

    let fact_store = debug
        .analysis
        .fact_store
        .as_ref()
        .expect("fact store snapshot");
    let frame = fact_store
        .government_frames
        .iter()
        .find(|frame| {
            frame.source == "VerbPrepositionalValencySeed"
                && frame.governor == "говорит"
                && frame.dependent == "задачу"
        })
        .expect("prepositional verb-government debug frame");
    assert_eq!(frame.confidence, "Strong");
    assert!(frame.blockers.is_empty());
    assert!(frame.conflict);
    let model_ref = frame.model_ref.as_ref().expect("debug model reference");
    assert_eq!(model_ref.lemma, "говорить");
    assert_eq!(
        model_ref.complement_kind,
        Some(orthos::VerbGovernmentComplementKind::PrepositionalObject)
    );
    assert_eq!(model_ref.preposition.as_deref(), Some("о"));
    assert_eq!(
        model_ref.source_id.as_ref().map(|source| source.as_str()),
        Some("project.verb_government_seed")
    );
}

#[test]
fn language_model_debug_limits_entries_without_hiding_counts() {
    let mut options = strict_options();
    options.debug = DebugOptions::enabled();
    options.debug.limits.max_language_model_entries = 0;
    let result = checker_with_morph("")
        .check_with_options("текст", &options)
        .unwrap();
    let language_model = result
        .debug
        .expect("debug report")
        .language_model
        .expect("language model snapshot");

    assert!(language_model.verb_government.entry_count > 0);
    assert!(language_model.verb_government.entries.is_empty());
    assert_eq!(language_model.adjective_government.entry_count, 18);
    assert!(language_model.adjective_government.entries.is_empty());
    assert_eq!(language_model.distributive_periods.entry_count, 1);
    assert!(language_model.distributive_periods.entries.is_empty());
    assert_eq!(language_model.partitive_quantifiers.entry_count, 1);
    assert!(language_model.partitive_quantifiers.entries.is_empty());
}

#[test]
fn debug_report_records_raw_suppressed_and_emitted_rule_counts() {
    let morph = "говорит\tговорить\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite|aspect=impf\n\
                 задачу\tзадача\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n";
    let mut options = strict_options();
    options.debug = DebugOptions::enabled();
    options
        .suppressions
        .file_rule_ids
        .insert("ru.grammar.verb_government_basic".to_owned());
    options
        .suppressions
        .file_rule_ids
        .insert("ru.grammar.preposition_government_basic".to_owned());
    let result = checker_with_morph(morph)
        .check_with_options("Он говорит о задачу.", &options)
        .unwrap();
    let debug = result.debug.as_ref().expect("debug report");

    let rule = debug
        .engine
        .rule_outputs
        .iter()
        .find(|item| item.rule_id == "ru.grammar.verb_government_basic")
        .expect("verb government rule output");
    assert_eq!(rule.raw_issue_count, 1);
    assert_eq!(rule.suppressed_issue_count, 1);
    assert_eq!(rule.emitted_issue_count, 0);
    // «о задачу» is not a preposition-level case violation («о стену» is valid
    // accusative government), so only the verb-level rule reports it.
    let preposition_rule = debug
        .engine
        .rule_outputs
        .iter()
        .find(|item| item.rule_id == "ru.grammar.preposition_government_basic")
        .expect("preposition government rule output");
    assert_eq!(preposition_rule.raw_issue_count, 0);
    assert_eq!(preposition_rule.suppressed_issue_count, 0);
    assert_eq!(preposition_rule.emitted_issue_count, 0);
    assert!(result.issues().is_empty());
}

#[test]
fn debug_report_exposes_clause_boundary_without_fabricated_government_frame() {
    let morph = "проверять\tпроверять\tVERB\tverb_form=infinitive|aspect=impf\n\
                 что\tчто\tCONJ\tindecl\n\
                 проекту\tпроект\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n";
    let mut options = strict_options();
    options.debug = DebugOptions::enabled();
    let result = checker_with_morph(morph)
        .check_with_options("проверять что проекту", &options)
        .unwrap();
    assert!(
        result
            .issues()
            .iter()
            .all(|issue| issue.rule_id != "ru.grammar.verb_government_basic")
    );

    let debug = result.debug.as_ref().expect("debug report");
    let fact_store = debug
        .analysis
        .fact_store
        .as_ref()
        .expect("fact store snapshot");
    assert!(
        fact_store
            .clause_boundaries
            .iter()
            .any(|boundary| boundary.marker == "что" && boundary.kind == "BeforeMarker")
    );
    assert!(fact_store.government_frames.iter().all(|frame| {
        !(frame.governor == "проверять" && frame.dependent == "проекту")
    }));
}

#[test]
fn debug_report_exposes_prepositional_relative_role_and_case() {
    let morph = "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
                 о\tо\tPREP\tindecl\n\
                 которую\tкоторый\tADJF\tgender=fem|number=sing|case=acc|animacy=inan\n\
                 говорили\tговорить\tVERB\tVERB|intr|number=plur|tense=past|mood=ind\n";
    let mut options = strict_options();
    options.debug = DebugOptions::enabled();
    let result = checker_with_morph(morph)
        .check_with_options("Книга, о которую говорили", &options)
        .unwrap();
    let clause = result
        .debug
        .as_ref()
        .unwrap()
        .analysis
        .fact_store
        .as_ref()
        .unwrap()
        .relative_clauses
        .first()
        .unwrap();
    assert_eq!(clause.relative_role, "prepositional_object");
    assert_eq!(
        clause.relative_expected_case.as_deref(),
        Some("Prepositional")
    );
}

#[test]
fn debug_report_exposes_typed_relative_clause_boundaries() {
    let morph = "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
                 которая\tкоторый\tADJF\tgender=fem|number=sing|case=nom\n\
                 работает\tработать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
                 стабильно\tстабильно\tADVB\t\n\
                 готова\tготовый\tADJS\tADJS|gender=fem|number=sing\n";
    let mut options = strict_options();
    options.debug = DebugOptions::enabled();
    let result = checker_with_morph(morph)
        .check_with_options("Система, которая работает стабильно готова", &options)
        .unwrap();
    let debug = result.debug.as_ref().expect("debug report");
    assert_eq!(debug.schema_version, 20);
    let facts = debug.analysis.fact_store.as_ref().expect("fact store");
    assert_eq!(facts.summary.relative_clauses, 1);
    let clause = facts
        .relative_clauses
        .first()
        .expect("relative clause debug entry");
    assert_eq!(clause.antecedent, "Система");
    assert_eq!(clause.relative_pronoun, "которая");
    assert_eq!(clause.predicate, "работает");
    assert_eq!(clause.relative_role, "subject");
    assert_eq!(clause.relative_expected_case.as_deref(), Some("Nominative"));
    assert_eq!(clause.main_predicate.as_deref(), Some("готова"));
    assert!(clause.closing_gap.is_some());
    assert!(!clause.explicit_closing_comma);
    assert_eq!(clause.confidence, "Strong");
}
