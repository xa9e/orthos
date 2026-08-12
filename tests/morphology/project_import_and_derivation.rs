#[test]
fn project_tsv_importer_parses_fixture_metadata_ids_and_stress() {
    let importer = ProjectTsvDictionaryImporter::curated("fixture.project", "Tiny project fixture");
    let lexicon = importer
        .import_lexicon(
            "замок\tзамок\tNOUN\tgender=masc|number=sing|case=nom\tlemma:zamok\tparadigm:1\tfixture.project\tза́мок\n",
        )
        .expect("fixture imports");

    let metadata = lexicon.metadata();
    assert_eq!(metadata.len(), 1);
    assert_eq!(metadata[0].source_id.as_str(), "fixture.project");
    assert_eq!(metadata[0].entry_count, Some(1));
    assert!(metadata[0].has_stress);

    let capabilities = lexicon.capabilities();
    assert!(capabilities.lexical_lookup);
    assert!(capabilities.returns_lemma_ids);
    assert!(capabilities.returns_paradigm_ids);
    assert!(capabilities.returns_provenance);
    assert_eq!(capabilities.ambiguity_policy, AmbiguityPolicy::ConservativeDiagnostics);
    assert_eq!(capabilities.unknown_token_behavior, UnknownTokenBehavior::NoAnalysis);
    assert_eq!(capabilities.stress, StressAvailability::Available);

    let analysis = &lexicon.analyze("ЗАМОК")[0];
    assert_eq!(analysis.lemma_id.as_ref().map(|id| id.as_str()), Some("lemma:zamok"));
    assert_eq!(analysis.paradigm_id.as_ref().map(|id| id.as_str()), Some("paradigm:1"));
    assert_eq!(analysis.source_id.as_ref().map(|id| id.as_str()), Some("fixture.project"));
    assert_eq!(analysis.stress.availability, StressAvailability::Available);
    assert_eq!(analysis.stress.stressed_form.as_deref(), Some("за́мок"));
}

#[test]
fn strict_importer_rejects_malformed_fixture_line() {
    let importer = ProjectTsvDictionaryImporter::curated("fixture.bad", "Malformed fixture");
    let error = importer
        .import_lexicon("только\tдве\n")
        .expect_err("strict importer rejects short rows");

    assert_eq!(error.line, Some(1));
    assert!(error.message.contains("expected at least 4 TSV columns"));
}


#[test]
fn derivation_model_returns_morpheme_segments() {
    let model = orthos::RussianDerivationModel::seed();
    let parses = model.analyze_word("писательница");
    let best = parses.first().expect("parse exists");

    assert!(best.root().is_some_and(|root| root.form == "пис"));
    assert!(best.suffixes().any(|suffix| suffix.form == "тель"));
    assert!(best.suffixes().any(|suffix| suffix.form == "ниц"));
}

#[test]
fn public_prefix_assimilation_helper_is_conservative() {
    let misspelled = orthos::prefix_final_z_s_suggestion("безсмертный").expect("suggestion");
    assert_eq!(misspelled.replacement, "бессмертный");
    assert!(orthos::prefix_final_z_s_suggestion("расист").is_none());
}

#[test]
fn subject_predicate_agreement_check_reports_past_gender_conflict() {
    let lexicon = lexicon(
        "девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom\n\
         пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite\n",
    );
    let check = subject_predicate_agreement_check(&lexicon.analyze("девочка")[0], &lexicon.analyze("пришёл")[0]);

    assert_eq!(check.compatibility, MorphCompatibility::Incompatible);
    assert!(check.conflicts.iter().any(|conflict| conflict.feature == AgreementFeatureKind::Gender));
}

#[test]
fn subject_predicate_agreement_requires_gender_for_short_adjective_predicate() {
    let lexicon = lexicon(
        "девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
         готов\tготовый\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
         готова\tготовый\tADJ\tgender=fem|number=sing|adj_form=short|degree=pos\n\
         готовая\tготовый\tADJ\tgender=fem|number=sing|case=nom|adj_form=full|degree=pos\n",
    );
    let subject = &lexicon.analyze("девочка")[0];
    let wrong = &lexicon.analyze("готов")[0];
    let right = &lexicon.analyze("готова")[0];
    let full = &lexicon.analyze("готовая")[0];

    let wrong_check = subject_predicate_agreement_check(subject, wrong);
    assert_eq!(wrong_check.compatibility, MorphCompatibility::Incompatible);
    assert!(wrong_check
        .conflicts
        .iter()
        .any(|conflict| conflict.feature == AgreementFeatureKind::Gender));
    assert_eq!(
        subject_predicate_agreement_check(subject, right).compatibility,
        MorphCompatibility::Compatible
    );
    assert_eq!(
        subject_predicate_agreement_check(subject, full).compatibility,
        MorphCompatibility::Unknown,
        "full adjective is not a predicate form in this relation"
    );
}

#[test]
fn subject_predicate_detector_fires_only_for_confident_adjacent_pairs() {
    let checker = Checker::new(corpus());
    let mut options = CheckOptions::default();
    options.rule_filter.profile = orthos::Profile::Strict;
    let issues = checker
        .check_with_options("Девочка пришёл. Дети пришли.", &options)
        .expect("check succeeds")
        .into_issues();

    assert_eq!(
        issues
            .iter()
            .filter(|issue| issue.rule_id == "ru.grammar.subject_predicate_agreement_basic")
            .count(),
        1
    );
}
