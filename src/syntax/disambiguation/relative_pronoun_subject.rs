fn is_relative_pronoun_reading(analysis: &crate::morph::MorphAnalysis) -> bool {
    analysis.lemma == "который" && analysis.pos.can_modify_noun()
}

fn relative_subject_predicate_is_reliable(readings: &[crate::morph::MorphAnalysis]) -> bool {
    let all_predicative_verbs = !readings.is_empty()
        && readings.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Verb
                && analysis.supports_subject_predicate_agreement()
                && !analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::Impersonal)
        });
    let has_intransitive = readings.iter().any(|analysis| {
        analysis
            .features
            .grammemes
            .contains(&crate::morph::Grammeme::Intransitive)
    });
    let has_transitive = readings.iter().any(|analysis| {
        analysis
            .features
            .grammemes
            .contains(&crate::morph::Grammeme::Transitive)
    });
    all_predicative_verbs && has_intransitive && !has_transitive
}

fn relative_predicate_is_reliable_transitive(readings: &[crate::morph::MorphAnalysis]) -> bool {
    let all_predicative_verbs = !readings.is_empty()
        && readings.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Verb
                && analysis.supports_subject_predicate_agreement()
                && !analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::Impersonal)
        });
    let has_transitive = readings.iter().any(|analysis| {
        analysis
            .features
            .grammemes
            .contains(&crate::morph::Grammeme::Transitive)
    });
    let has_intransitive = readings.iter().any(|analysis| {
        analysis
            .features
            .grammemes
            .contains(&crate::morph::Grammeme::Intransitive)
    });
    all_predicative_verbs && has_transitive && !has_intransitive
}

fn relative_subject_predicate_features_are_compatible(
    relative: &crate::morph::MorphAnalysis,
    predicate: &crate::morph::MorphAnalysis,
) -> bool {
    if let (Some(relative_number), Some(predicate_number)) =
        (relative.features.number, predicate.features.number)
        && relative_number != predicate_number
    {
        return false;
    }
    if predicate.requires_subject_gender_agreement()
        && let (Some(relative_gender), Some(predicate_gender)) =
            (relative.features.gender, predicate.features.gender)
        && relative_gender != predicate_gender
    {
        return false;
    }
    true
}
