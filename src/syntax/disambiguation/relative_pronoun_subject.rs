/// Narrows an ambiguous `который` form to nominative when a local clause
/// proves that it must be the subject of an immediately following predicate.
///
/// The projection is deliberately narrow. Finite verbs license it only when
/// every surviving predicate reading is intransitive; transitive predicates
/// keep object-vs-subject ambiguity explicit. This lets `который работает`
/// become a safe subject while leaving `который использует ...` untouched.
fn apply_relative_pronoun_subject_projection(
    tokens: &[Token<'_>],
    readings: &mut [Vec<crate::morph::MorphAnalysis>],
    trace: &mut DisambiguationTrace,
) {
    for relative_idx in 0..tokens.len() {
        if tokens[relative_idx].kind != TokenKind::Word
            || !readings[relative_idx]
                .iter()
                .any(is_relative_pronoun_reading)
        {
            continue;
        }
        let Some(predicate_idx) = adjacent_word_index(tokens, relative_idx) else {
            continue;
        };
        if !relative_subject_predicate_is_reliable(&readings[predicate_idx])
            || relative_object_has_explicit_subject(
                tokens,
                readings,
                relative_idx,
                predicate_idx,
            )
        {
            continue;
        }
        let observed_has_nominative = readings[relative_idx].iter().any(|analysis| {
            is_relative_pronoun_reading(analysis)
                && analysis.features.case == Some(crate::morph::Case::Nominative)
        });
        if relative_predicate_has_reviewed_non_accusative_object(&readings[predicate_idx])
            && !observed_has_nominative
        {
            continue;
        }
        let nominative_relatives = readings[relative_idx]
            .iter()
            .filter(|analysis| {
                is_relative_pronoun_reading(analysis)
                    && analysis.features.case == Some(crate::morph::Case::Nominative)
            })
            .cloned()
            .collect::<Vec<_>>();
        if nominative_relatives.is_empty()
            || !nominative_relatives.iter().any(|relative| {
                readings[predicate_idx]
                    .iter()
                    .any(|predicate| relative_subject_predicate_features_are_compatible(relative, predicate))
            })
        {
            continue;
        }
        let has_non_nominative = readings[relative_idx].iter().any(|analysis| {
            is_relative_pronoun_reading(analysis)
                && analysis.features.case != Some(crate::morph::Case::Nominative)
        });
        if !has_non_nominative {
            continue;
        }

        remove_readings(
            readings,
            relative_idx,
            tokens,
            trace,
            DisambiguationConstraint::RelativePronounSubjectProjection,
            predicate_idx,
            |analysis| {
                is_relative_pronoun_reading(analysis)
                    && analysis.features.case != Some(crate::morph::Case::Nominative)
            },
            |_| {
                "non-nominative relative-pronoun reading cannot fill the proven subject slot before an intransitive predicate"
                    .to_owned()
            },
        );
    }
}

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

fn relative_predicate_is_reliable_transitive(
    readings: &[crate::morph::MorphAnalysis],
) -> bool {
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
