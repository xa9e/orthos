fn project_finite_copula_for_subject_context(
    analyses: Vec<crate::morph::MorphAnalysis>,
    subject_analyses: &[crate::morph::MorphAnalysis],
) -> Option<Vec<crate::morph::MorphAnalysis>> {
    let analyses = crate::morph::prefer_project_analyses(analyses);
    if analyses.is_empty()
        || !subject_analyses.iter().any(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Noun
                    | crate::morph::PartOfSpeech::Pronoun
                    | crate::morph::PartOfSpeech::Numeral
            ) && analysis.features.case == Some(crate::morph::Case::Nominative)
        })
    {
        return None;
    }

    let finite = analyses
        .iter()
        .filter(|analysis| finite_copula_analysis(analysis))
        .cloned()
        .collect::<Vec<_>>();
    if finite.is_empty() {
        return None;
    }
    let only_contextually_safe_homonyms = analyses.iter().all(|analysis| {
        finite_copula_analysis(analysis)
            || analysis.pos == crate::morph::PartOfSpeech::Particle
            || (analysis.pos == crate::morph::PartOfSpeech::Noun
                && lower_ru(&analysis.lemma) == "быль")
    });
    only_contextually_safe_homonyms.then_some(finite)
}

fn finite_copula_analysis(analysis: &crate::morph::MorphAnalysis) -> bool {
    analysis.pos == crate::morph::PartOfSpeech::Verb
        && lower_ru(&analysis.lemma) == "быть"
        && analysis.supports_subject_predicate_agreement()
        && analysis.features.mood != Some(crate::morph::Mood::Imperative)
}

fn predicate_is_finite_copula(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    !analyses.is_empty() && analyses.iter().all(finite_copula_analysis)
}


fn project_postposed_copula_subject_analyses(
    token: &Token<'_>,
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Option<Vec<crate::morph::MorphAnalysis>> {
    let analyses = crate::morph::prefer_project_analyses(analyses);
    if analyses.is_empty() {
        return None;
    }
    let roles_are_locally_resolvable = analyses.iter().all(|analysis| {
        (matches!(
            analysis.pos,
            crate::morph::PartOfSpeech::Noun
                | crate::morph::PartOfSpeech::Pronoun
                | crate::morph::PartOfSpeech::Numeral
        ) && matches!(
            analysis.features.case,
            Some(crate::morph::Case::Nominative | crate::morph::Case::Accusative)
        )) || (analysis.pos == crate::morph::PartOfSpeech::Verb
            && analysis.features.mood == Some(crate::morph::Mood::Imperative))
    });
    if !roles_are_locally_resolvable {
        return None;
    }
    let projected = project_subject_analyses(token, analyses);
    (!projected.is_empty()).then_some(projected)
}
