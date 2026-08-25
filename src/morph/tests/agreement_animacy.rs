#[test]
fn masculine_accusative_modifier_agreement_uses_known_animacy() {
    let animate_modifier = MorphAnalysis::new(
        "здорового",
        "здоровый",
        PartOfSpeech::Adjective,
        MorphFeatures::parse("gender=masc|number=sing|case=acc|animacy=anim"),
    );
    let inanimate_noun = MorphAnalysis::new(
        "демократизм",
        "демократизм",
        PartOfSpeech::Noun,
        MorphFeatures::parse("gender=masc|number=sing|case=acc|animacy=inan"),
    );
    let check = adj_noun_agreement_check(&animate_modifier, &inanimate_noun);
    assert!(check.is_confident_rejection());
    assert!(check
        .conflicts
        .iter()
        .any(|conflict| conflict.feature == AgreementFeatureKind::Animacy));
}

#[test]
fn masculine_accusative_modifier_agreement_stays_unknown_when_animacy_is_unknown() {
    let modifier = MorphAnalysis::new(
        "тестового",
        "тестовый",
        PartOfSpeech::Adjective,
        MorphFeatures::parse("gender=masc|number=sing|case=acc"),
    );
    let noun = MorphAnalysis::new(
        "объект",
        "объект",
        PartOfSpeech::Noun,
        MorphFeatures::parse("gender=masc|number=sing|case=acc|animacy=inan"),
    );
    let check = adj_noun_agreement_check(&modifier, &noun);
    assert_eq!(check.compatibility, MorphCompatibility::Unknown);
    assert!(check.unknown_features.contains(&AgreementFeatureKind::Animacy));
}
