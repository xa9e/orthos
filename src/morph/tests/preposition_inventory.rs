#[test]
fn extended_russian_preposition_seed_covers_common_genitive_governors() {
    let registry = PrepositionGovernmentRegistry::russian_seed();
    for preposition in [
        "вместо", "внутри", "внутрь", "мимо", "насчёт", "позади", "помимо",
        "поперёк", "посреди", "поверх", "средь", "вследствие",
    ] {
        assert_eq!(
            registry.allows_case(preposition, Case::Genitive),
            MorphCompatibility::Compatible,
            "{preposition} must govern genitive"
        );
        assert_eq!(
            registry.allows_case(preposition, Case::Instrumental),
            MorphCompatibility::Incompatible,
            "{preposition} must reject instrumental"
        );
        assert!(is_known_russian_preposition(preposition));
    }
    let causal = registry.lookup("вследствие");
    assert_eq!(causal.len(), 1);
    assert_eq!(
        causal[0].source_id.as_ref().map(|source| source.as_str()),
        Some("project.preposition_government_seed")
    );
}

#[test]
fn extended_russian_preposition_seed_covers_phonetic_variants() {
    let registry = PrepositionGovernmentRegistry::russian_seed();
    for preposition in ["к", "ко"] {
        assert_eq!(
            registry.allows_case(preposition, Case::Dative),
            MorphCompatibility::Compatible
        );
        assert_eq!(
            registry.allows_case(preposition, Case::Instrumental),
            MorphCompatibility::Incompatible
        );
    }
    for preposition in ["над", "надо", "перед", "передо"] {
        assert_eq!(
            registry.allows_case(preposition, Case::Instrumental),
            MorphCompatibility::Compatible
        );
    }
    for preposition in ["о", "об", "обо"] {
        assert_eq!(
            registry.allows_case(preposition, Case::Prepositional),
            MorphCompatibility::Compatible
        );
    }
    assert_eq!(
        registry.allows_case("изо", Case::Genitive),
        MorphCompatibility::Compatible
    );
}

#[test]
fn extended_russian_preposition_seed_covers_accusative_spatial_and_temporal_forms() {
    let registry = PrepositionGovernmentRegistry::russian_seed();
    for preposition in ["спустя", "сквозь"] {
        assert_eq!(
            registry.allows_case(preposition, Case::Accusative),
            MorphCompatibility::Compatible
        );
        assert_eq!(
            registry.allows_case(preposition, Case::Dative),
            MorphCompatibility::Incompatible
        );
    }
}
