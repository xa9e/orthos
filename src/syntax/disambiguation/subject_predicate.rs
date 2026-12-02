/// Prunes local subject-predicate ambiguities after a compatible pair is
/// already licensed by the context. If all predicate readings conflict, the
/// probable grammar error remains visible to detectors.
fn apply_subject_predicate_agreement(
    tokens: &[Token<'_>],
    readings: &mut [Vec<crate::morph::MorphAnalysis>],
    trace: &mut DisambiguationTrace,
) {
    for subject_idx in 0..tokens.len() {
        if tokens[subject_idx].kind != TokenKind::Word {
            continue;
        }
        if previous_adjacent_word_index(tokens, subject_idx).is_some() {
            continue;
        }
        let Some(predicate_idx) = adjacent_word_index(tokens, subject_idx) else {
            continue;
        };

        // A preposed accusative object can belong to an imperative
        // ("Документы вышли"). Agreement cannot prove nominative before
        // the competing command reading has been ruled out independently.
        if !is_reliable_subject(&readings[subject_idx])
            && readings[predicate_idx].iter().any(|a| {
                a.features.mood == Some(crate::morph::Mood::Imperative)
            })
        {
            continue;
        }

        let predicate_initially_reliable = is_reliable_predicate(&readings[predicate_idx]);
        if predicate_initially_reliable
            && can_project_sentence_final_subject(tokens, readings, subject_idx, predicate_idx)
        {
            remove_readings(
                readings,
                subject_idx,
                tokens,
                trace,
                DisambiguationConstraint::SubjectPredicateRoleProjection,
                predicate_idx,
                |analysis| !is_subject_reading(analysis),
                |_| {
                    "oblique nominal homonym cannot fill the proven sentence-final subject-predicate subject slot"
                        .to_owned()
                },
            );
        }

        let subject_reliable = is_reliable_subject(&readings[subject_idx]);
        if subject_reliable {
            let projected = project_predicate_readings_for_explicit_pronoun_subject(
                &readings[subject_idx],
                readings[predicate_idx].clone(),
            );
            if projected.len() < readings[predicate_idx].len() {
                remove_readings(
                    readings,
                    predicate_idx,
                    tokens,
                    trace,
                    DisambiguationConstraint::SubjectPredicateRoleProjection,
                    subject_idx,
                    |analysis| analysis.features.mood == Some(crate::morph::Mood::Imperative),
                    |_| {
                        "imperative homonym is incompatible with an explicit first/third-person pronoun subject"
                            .to_owned()
                    },
                );
            }
        }
        if subject_reliable
            && can_project_sentence_final_short_predicate(tokens, readings, predicate_idx)
        {
            remove_readings(
                readings,
                predicate_idx,
                tokens,
                trace,
                DisambiguationConstraint::SubjectPredicateRoleProjection,
                subject_idx,
                |analysis| !is_predicate_reading(analysis),
                |_| {
                    "oblique nominal homonym cannot fill the proven sentence-final predicate slot"
                        .to_owned()
                },
            );
        }

        let predicate_reliable = is_reliable_predicate(&readings[predicate_idx]);
        if !subject_reliable && !predicate_reliable {
            continue;
        }
        if subject_reliable
            && !predicate_reliable
            && mixed_candidate_precedes_reliable_predicate(tokens, readings, predicate_idx)
        {
            continue;
        }

        let has_compatible_pair = readings[subject_idx].iter().any(|subject| {
            is_subject_reading(subject)
                && readings[predicate_idx].iter().any(|predicate| {
                    is_predicate_reading(predicate)
                        && subject_predicate_pair_is_compatible(subject, predicate)
                })
        });
        if !has_compatible_pair {
            continue;
        }

        if subject_reliable {
            let subject_readings = readings[subject_idx].clone();
            remove_readings(
                readings,
                predicate_idx,
                tokens,
                trace,
                DisambiguationConstraint::SubjectPredicateAgreement,
                subject_idx,
                |analysis| {
                    !is_predicate_reading(analysis)
                        || !subject_readings.iter().any(|subject| {
                            subject_predicate_pair_is_compatible(subject, analysis)
                        })
                },
                |_| "reading is not compatible with the adjacent subject".to_owned(),
            );
        }
        if predicate_reliable {
            let predicate_readings = readings[predicate_idx].clone();
            remove_readings(
                readings,
                subject_idx,
                tokens,
                trace,
                DisambiguationConstraint::SubjectPredicateAgreement,
                predicate_idx,
                |analysis| {
                    !is_subject_reading(analysis)
                        || !predicate_readings.iter().any(|predicate| {
                            subject_predicate_pair_is_compatible(analysis, predicate)
                        })
                },
                |_| "reading is not compatible with the adjacent predicate".to_owned(),
            );
        }
    }
}

fn mixed_candidate_precedes_reliable_predicate(
    tokens: &[Token<'_>],
    readings: &[Vec<crate::morph::MorphAnalysis>],
    candidate_idx: usize,
) -> bool {
    let candidate = &readings[candidate_idx];
    if candidate.is_empty()
        || !candidate.iter().any(is_predicate_reading)
        || !candidate.iter().any(|analysis| !is_predicate_reading(analysis))
    {
        return false;
    }
    let Some(next_idx) = adjacent_word_index(tokens, candidate_idx) else {
        return false;
    };
    is_reliable_predicate(&readings[next_idx])
}

fn can_project_sentence_final_subject(
    tokens: &[Token<'_>],
    readings: &[Vec<crate::morph::MorphAnalysis>],
    subject_idx: usize,
    predicate_idx: usize,
) -> bool {
    if !token_is_sentence_final(tokens, predicate_idx) {
        return false;
    }
    let analyses = &readings[subject_idx];
    if analyses.is_empty() || !analyses.iter().any(is_subject_reading) {
        return false;
    }
    let non_subjects = analyses
        .iter()
        .filter(|analysis| !is_subject_reading(analysis))
        .collect::<Vec<_>>();
    !non_subjects.is_empty()
        && non_subjects.iter().all(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Noun
                    | crate::morph::PartOfSpeech::Pronoun
                    | crate::morph::PartOfSpeech::Numeral
            ) && matches!(
                analysis.features.case,
                Some(case) if case != crate::morph::Case::Nominative
            )
        })
}

fn can_project_sentence_final_short_predicate(
    tokens: &[Token<'_>],
    readings: &[Vec<crate::morph::MorphAnalysis>],
    predicate_idx: usize,
) -> bool {
    let analyses = &readings[predicate_idx];
    if analyses.is_empty()
        || !analyses.iter().any(is_short_nominal_predicate_reading)
    {
        return false;
    }
    let non_predicates = analyses
        .iter()
        .filter(|analysis| !is_predicate_reading(analysis))
        .collect::<Vec<_>>();
    if non_predicates.is_empty()
        || !non_predicates.iter().all(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Noun
                    | crate::morph::PartOfSpeech::Pronoun
                    | crate::morph::PartOfSpeech::Numeral
            ) && matches!(
                analysis.features.case,
                Some(case) if case != crate::morph::Case::Nominative
            )
        })
    {
        return false;
    }

    token_is_sentence_final(tokens, predicate_idx)
}

fn token_is_sentence_final(tokens: &[Token<'_>], token_idx: usize) -> bool {
    next_non_space_token(tokens, token_idx).is_none_or(|next_idx| {
        tokens[next_idx].kind == TokenKind::Punctuation
            && tokens[next_idx]
                .text
                .chars()
                .all(|ch| matches!(ch, '.' | '!' | '?'))
    })
}

fn is_short_nominal_predicate_reading(analysis: &crate::morph::MorphAnalysis) -> bool {
    matches!(
        analysis.pos,
        crate::morph::PartOfSpeech::Adjective | crate::morph::PartOfSpeech::Participle
    ) && analysis.supports_subject_predicate_agreement()
}
