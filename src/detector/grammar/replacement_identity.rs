fn same_inflection_variant_tags(
    candidate: &crate::morph::MorphAnalysis,
    observed: &crate::morph::MorphAnalysis,
) -> bool {
    let candidate_variants = candidate
        .features
        .normalized_tags
        .iter()
        .filter(|tag| tag.starts_with("v_"))
        .collect::<BTreeSet<_>>();
    let observed_variants = observed
        .features
        .normalized_tags
        .iter()
        .filter(|tag| tag.starts_with("v_"))
        .collect::<BTreeSet<_>>();
    candidate_variants == observed_variants
}
