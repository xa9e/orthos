fn project_context_locked_attributive_modifier_analyses(
    token: &Token<'_>,
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    prefer_specific_inflection_analyses(prefer_common_readings_for_lowercase(token, analyses))
        .into_iter()
        .filter(analysis_can_be_attributive_modifier)
        .collect()
}

fn project_context_locked_attributive_head_analyses(
    token: &Token<'_>,
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    prefer_specific_inflection_analyses(prefer_common_readings_for_lowercase(token, analyses))
        .into_iter()
        .filter(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
        .collect()
}

pub(crate) fn project_proven_attributive_modifier_analyses(
    token: &Token<'_>,
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    let analyses = prefer_specific_inflection_analyses(prefer_common_readings_for_lowercase(
        token, analyses,
    ));
    if analyses.is_empty() || !analyses.iter().all(analysis_can_be_attributive_modifier) {
        return Vec::new();
    }
    analyses
}

pub(crate) fn project_bounded_attributive_modifier_analyses(
    token: &Token<'_>,
    analyses: Vec<crate::morph::MorphAnalysis>,
    head_analyses: &[crate::morph::MorphAnalysis],
) -> Vec<crate::morph::MorphAnalysis> {
    let analyses = prefer_common_readings_for_lowercase(token, analyses);
    let projected = analyses
        .into_iter()
        .filter(analysis_can_be_attributive_modifier)
        .filter(|analysis| {
            attributive_modifier_agrees_with_nominal(
                std::slice::from_ref(analysis),
                head_analyses,
            )
        })
        .collect::<Vec<_>>();
    let Some(first) = projected.first() else {
        return Vec::new();
    };
    if projected
        .iter()
        .any(|analysis| analysis.lemma != first.lemma || analysis.pos != first.pos)
    {
        return Vec::new();
    }
    projected
}

fn project_contextual_head_after_proven_modifier(
    token: &Token<'_>,
    analyses: Vec<crate::morph::MorphAnalysis>,
    modifier_analyses: &[crate::morph::MorphAnalysis],
) -> Vec<crate::morph::MorphAnalysis> {
    if modifier_analyses.is_empty()
        || modifier_analyses
            .iter()
            .any(|analysis| analysis.features.normalized_tags.contains("subx"))
    {
        return Vec::new();
    }
    let analyses = prefer_specific_inflection_analyses(prefer_common_readings_for_lowercase(
        token, analyses,
    ));
    let has_noun = analyses
        .iter()
        .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun);
    let only_noun_or_finite_verb = analyses.iter().all(|analysis| {
        analysis.pos == crate::morph::PartOfSpeech::Noun
            || (analysis.pos == crate::morph::PartOfSpeech::Verb
                && analysis.supports_subject_predicate_agreement())
    });
    if !has_noun || !only_noun_or_finite_verb {
        return Vec::new();
    }
    analyses
        .into_iter()
        .filter(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
        .collect()
}

pub(crate) fn project_proven_attributive_head_analyses(
    token: &Token<'_>,
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    let analyses = prefer_specific_inflection_analyses(prefer_common_readings_for_lowercase(
        token, analyses,
    ));
    if analyses.is_empty()
        || !analyses
            .iter()
            .all(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
    {
        return Vec::new();
    }
    analyses
}

fn analysis_can_be_attributive_modifier(analysis: &crate::morph::MorphAnalysis) -> bool {
    analysis.pos.can_modify_noun()
        && analysis.features.adjective_form != Some(crate::morph::AdjectiveForm::Short)
        && !analysis.features.normalized_tags.contains("adjs")
        && !analysis.features.normalized_tags.contains("prts")
        && !matches!(analysis.features.degree, Some(crate::morph::Degree::Comparative))
        && !analysis_is_unproven_relative_pronoun(analysis)
}

fn analysis_is_unproven_relative_pronoun(analysis: &crate::morph::MorphAnalysis) -> bool {
    lower_ru(&analysis.lemma) == "который"
        && (analysis.features.normalized_tags.contains("apro")
            || analysis.features.normalized_tags.contains("subx")
            || analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::Relative))
}
