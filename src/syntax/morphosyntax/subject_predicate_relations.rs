fn subject_predicate_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let candidates = adjacent_subject_predicate_candidates(tokens);
    let mut relations = candidates
        .iter()
        .filter_map(|candidate| {
            forward_subject_predicate_relation(tokens, candidate, analyses_for_token)
        })
        .collect::<Vec<_>>();
    relations.extend(candidates.iter().filter_map(|candidate| {
        postposed_subject_predicate_relation(tokens, candidate, analyses_for_token)
    }));
    relations.extend(postposed_modified_subject_predicate_relations(
        tokens,
        analyses_for_token,
    ));
    relations
}

fn forward_subject_predicate_relation<'a>(
    tokens: &[Token<'a>],
    candidate: &SyntaxRelationCandidate<'a>,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Option<MorphosyntacticRelation<'a>> {
    let subject_index = token_index_by_span(tokens, candidate.left.span)?;
    let predicate_index = token_index_by_span(tokens, candidate.right.span)?;
    let subject_readings = analyses_for_token(subject_index);
    if !readings_prove_nominative_subject(&subject_readings)
        || !adjacent_subject_context_is_safe(
            tokens,
            subject_index,
            predicate_index,
            &subject_readings,
            analyses_for_token,
        )
    {
        return None;
    }
    let predicate_readings = analyses_for_token(predicate_index);
    build_subject_predicate_relation(
        candidate,
        subject_index,
        candidate.left.clone(),
        subject_readings,
        predicate_index,
        candidate.right.clone(),
        predicate_readings,
    )
}

#[allow(clippy::too_many_arguments)]
fn adjacent_subject_context_is_safe(
    tokens: &[Token<'_>],
    subject_index: usize,
    predicate_index: usize,
    subject_readings: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    if subject_candidate_is_final_member_of_nominal_list(
        tokens,
        subject_index,
        predicate_index,
        analyses_for_token,
    ) {
        return false;
    }

    if subject_candidate_has_competing_nominal_structure(
        tokens,
        subject_index,
        predicate_index,
        subject_readings,
        analyses_for_token,
    ) {
        return false;
    }

    if subject_is_head_of_prepositional_nominal_group(
        tokens,
        subject_index,
        analyses_for_token,
    ) {
        return false;
    }
    let Some(previous_index) = previous_non_space_token(tokens, subject_index) else {
        return true;
    };
    let previous = &tokens[previous_index];
    if previous.kind == TokenKind::Word
        && (is_coordination_conjunction(previous.text)
            || crate::morph::is_known_russian_preposition(previous.text))
    {
        return false;
    }

    let subject_is_proper = subject_readings.iter().any(|analysis| {
        analysis
            .features
            .grammemes
            .contains(&crate::morph::Grammeme::ProperName)
    });
    if !subject_is_proper {
        return true;
    }
    previous_word_token(tokens, subject_index).is_none_or(|previous_word_index| {
        !only_whitespace_between(tokens, previous_word_index, subject_index)
            || !analyses_for_token(previous_word_index).iter().any(|analysis| {
                analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::ProperName)
            })
    })
}

fn subject_candidate_has_competing_nominal_structure(
    tokens: &[Token<'_>],
    subject_index: usize,
    predicate_index: usize,
    subject_readings: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    subject_is_reciprocal_group_head(
        tokens,
        subject_index,
        predicate_index,
        subject_readings,
        analyses_for_token,
    ) || subject_is_appositive_name_tail(
        tokens,
        subject_index,
        subject_readings,
        analyses_for_token,
    ) || subject_has_unknown_capitalized_name_part(
        tokens,
        subject_index,
        predicate_index,
        subject_readings,
        analyses_for_token,
    )
}

fn subject_is_reciprocal_group_head(
    tokens: &[Token<'_>],
    subject_index: usize,
    predicate_index: usize,
    subject_readings: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    if !subject_readings
        .iter()
        .any(|analysis| morph_lookup_key(&analysis.lemma) == "друг")
    {
        return false;
    }
    let Some(next_index) = next_word_token(tokens, subject_index) else {
        return false;
    };
    if next_index >= predicate_index || !only_whitespace_between(tokens, subject_index, next_index) {
        return false;
    }
    analyses_for_token(next_index).iter().any(|analysis| {
        morph_lookup_key(&analysis.lemma) == "друг"
            && matches!(analysis.features.case, Some(case) if case != crate::morph::Case::Nominative)
    })
}

fn subject_is_appositive_name_tail(
    tokens: &[Token<'_>],
    subject_index: usize,
    subject_readings: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let subject_looks_named = token_is_uppercase_abbreviation(&tokens[subject_index])
        || subject_readings.iter().any(|analysis| {
            analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::ProperName)
        });
    if !subject_looks_named {
        return false;
    }
    let Some(previous_index) = previous_word_token(tokens, subject_index) else {
        return false;
    };
    if !only_whitespace_between(tokens, previous_index, subject_index) {
        return false;
    }
    let previous_readings = analyses_for_token(previous_index);
    !previous_readings.is_empty()
        && previous_readings.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Noun
                && analysis.features.case == Some(crate::morph::Case::Nominative)
                && !analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::ProperName)
        })
}

fn subject_has_unknown_capitalized_name_part(
    tokens: &[Token<'_>],
    subject_index: usize,
    predicate_index: usize,
    subject_readings: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let subject_is_proper = subject_readings.iter().any(|analysis| {
        analysis
            .features
            .grammemes
            .contains(&crate::morph::Grammeme::ProperName)
    });
    subject_is_proper
        && tokens[subject_index + 1..predicate_index]
            .iter()
            .enumerate()
            .any(|(offset, token)| {
                let token_index = subject_index + 1 + offset;
                token.kind == TokenKind::Word
                    && token.text.chars().next().is_some_and(char::is_uppercase)
                    && analyses_for_token(token_index).is_empty()
            })
}

fn token_is_uppercase_abbreviation(token: &Token<'_>) -> bool {
    let letters = token
        .text
        .chars()
        .filter(|character| character.is_alphabetic())
        .collect::<Vec<_>>();
    letters.len() >= 2 && letters.iter().all(|character| character.is_uppercase())
}

fn readings_prove_nominative_subject(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    let subject_readings = analyses
        .iter()
        .filter(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Noun
                    | crate::morph::PartOfSpeech::Pronoun
                    | crate::morph::PartOfSpeech::Numeral
            )
        })
        .collect::<Vec<_>>();
    !subject_readings.is_empty()
        && subject_readings.iter().all(|analysis| {
            analysis.features.case == Some(crate::morph::Case::Nominative)
        })
}

fn project_subject_analyses(
    token: &Token<'_>,
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    prefer_common_readings_for_lowercase(
        token,
        analyses.into_iter().filter(is_subject_analysis).collect(),
    )
}

fn readings_prove_predicate_role(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            is_predicate_analysis(analysis)
                && analysis.features.mood != Some(crate::morph::Mood::Imperative)
        })
}

fn project_predicate_analyses(
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    analyses.into_iter().filter(is_predicate_analysis).collect()
}
