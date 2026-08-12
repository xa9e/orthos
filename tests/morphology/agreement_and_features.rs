#[test]
fn compatible_adj_noun_analyses_are_accepted() {
    let lexicon = lexicon(
        "красивый\tкрасивый\tADJ\tgender=masc|number=sing|case=nom\n\
         дом\tдом\tNOUN\tgender=masc|number=sing|case=nom\n",
    );
    let adj = &lexicon.analyze("красивый")[0];
    let noun = &lexicon.analyze("дом")[0];

    assert!(can_agree_as_adj_noun(adj, noun));
    assert!(!confidently_reject_adj_noun_agreement(
        &lexicon.analyze("красивый"),
        &lexicon.analyze("дом")
    ));
}

#[test]
fn incompatible_adj_noun_analyses_are_confidently_rejected() {
    let lexicon = lexicon(
        "красивый\tкрасивый\tADJ\tgender=masc|number=sing|case=nom\n\
         машина\tмашина\tNOUN\tgender=fem|number=sing|case=nom\n",
    );

    assert!(confidently_reject_adj_noun_agreement(
        &lexicon.analyze("красивый"),
        &lexicon.analyze("машина")
    ));
}

#[test]
fn ambiguous_analyses_do_not_trigger_demo_agreement_rule() {
    let lexicon = lexicon(
        "новые\tновый\tADJ\tnumber=plur|case=nom\n\
         дома\tдом\tNOUN\tgender=masc|number=sing|case=gen\n\
         дома\tдом\tNOUN\tgender=masc|number=plur|case=nom\n",
    );
    let checker = Checker::with_morph_lexicon(corpus(), lexicon);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = orthos::Profile::Strict;
    let issues = checker
        .check_with_options("новые дома", &options)
        .expect("check succeeds")
        .into_issues();

    assert!(!issues
        .iter()
        .any(|issue| issue.rule_id == "ru.grammar.adj_noun_agreement_demo"));
}

#[test]
fn unknown_tokens_do_not_trigger_demo_agreement_rule() {
    let checker = Checker::with_morph_lexicon(corpus(), MorphLexicon::empty());
    let mut options = CheckOptions::default();
    options.rule_filter.profile = orthos::Profile::Strict;
    let issues = checker
        .check_with_options("красивый машина", &options)
        .expect("check succeeds")
        .into_issues();

    assert!(!issues
        .iter()
        .any(|issue| issue.rule_id == "ru.grammar.adj_noun_agreement_demo"));
}

#[test]
fn demo_agreement_is_available_only_in_grammar_research_profile() {
    let checker = Checker::new(corpus());
    let mut options = CheckOptions::default();
    options.rule_filter.profile = orthos::Profile::GrammarResearch;
    let issues = checker
        .check_with_options("красивый машина", &options)
        .expect("check succeeds")
        .into_issues();

    assert!(issues
        .iter()
        .any(|issue| issue.rule_id == "ru.grammar.adj_noun_agreement_demo"));
}

#[test]
fn feature_normalization_accepts_opencorpora_aliases() {
    let features = MorphFeatures::parse("femn|plur|gent|ADJF|@Name|unknown-tag|form=plen");

    assert_eq!(features.gender, Some(Gender::Feminine));
    assert_eq!(features.number, Some(Number::Plural));
    assert_eq!(features.case, Some(Case::Genitive));
    assert_eq!(features.adjective_form, Some(AdjectiveForm::Full));
    assert!(features.grammemes.contains(&Grammeme::ProperName));
    assert!(features.normalized_tags.contains("unknown_tag"));
    assert!(!features.unrecognized_tags.contains("ADJF"));
    assert!(features.unrecognized_tags.contains("unknown-tag"));
}

#[test]
fn opencorpora_structural_tags_are_typed_instead_of_marked_unknown() {
    let features = MorphFeatures::parse(
        "VERB|indc|Name|Surn|Patr|Geox|Orgn|Fixd|Impe|Anum|Coll|Poss",
    );

    assert_eq!(features.mood, Some(orthos::Mood::Indicative));
    assert!(features.grammemes.contains(&Grammeme::ProperName));
    assert!(features.grammemes.contains(&Grammeme::Indeclinable));
    assert!(features.grammemes.contains(&Grammeme::Impersonal));
    assert!(features.grammemes.contains(&Grammeme::Ordinal));
    assert!(features.grammemes.contains(&Grammeme::Collective));
    assert!(features.grammemes.contains(&Grammeme::Possessive));
    for tag in [
        "VERB", "indc", "Name", "Surn", "Patr", "Geox", "Orgn", "Fixd", "Impe",
        "Anum", "Coll", "Poss",
    ] {
        assert!(!features.unrecognized_tags.contains(tag), "{tag}");
    }
}

#[test]
fn opencorpora_primary_case_variants_keep_core_case_semantics() {
    assert_eq!(MorphFeatures::parse("gen1").case, Some(Case::Genitive));
    assert_eq!(
        MorphFeatures::parse("loc1").case,
        Some(Case::Prepositional)
    );
    assert_eq!(MorphFeatures::parse("gen2").case, Some(Case::Partitive));
    assert_eq!(MorphFeatures::parse("loc2").case, Some(Case::Locative));
}
