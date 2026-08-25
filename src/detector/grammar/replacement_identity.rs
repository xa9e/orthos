fn same_inflection_variant_tags(
    candidate: &crate::morph::MorphAnalysis,
    observed: &crate::morph::MorphAnalysis,
) -> bool {
    inflection_variant_tags(candidate) == inflection_variant_tags(observed)
}

fn inflection_variant_tags(
    analysis: &crate::morph::MorphAnalysis,
) -> BTreeSet<&str> {
    analysis
        .features
        .normalized_tags
        .iter()
        .map(String::as_str)
        .filter(|tag| is_inflection_variant_tag(tag))
        .collect()
}

fn is_inflection_variant_tag(tag: &str) -> bool {
    tag.starts_with("v_")
        || matches!(
            tag,
            "dist" | "infr" | "slng" | "arch" | "litr" | "erro"
        )
}
