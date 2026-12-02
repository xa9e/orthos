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
    relations.extend(bounded_transparent_subject_predicate_relations(
        tokens,
        analyses_for_token,
    ));
    relations.extend(preposed_modified_subject_predicate_relations(
        tokens,
        &relations,
        analyses_for_token,
    ));
    relations.extend(genitive_dependent_subject_predicate_relations(
        tokens,
        &relations,
        analyses_for_token,
    ));
    relations.extend(postpositive_possessive_subject_predicate_relations(
        tokens,
        analyses_for_token,
    ));
    relations.extend(bounded_personal_pronoun_subject_predicate_relations(
        tokens,
        analyses_for_token,
    ));
    relations.extend(appositive_technical_name_subject_predicate_relations(
        tokens,
        analyses_for_token,
    ));
    relations.extend(candidates.iter().filter_map(|candidate| {
        postposed_subject_predicate_relation(tokens, candidate, analyses_for_token)
    }));
    relations.extend(postposed_modified_subject_predicate_relations(
        tokens,
        analyses_for_token,
    ));
    relations.extend(recovered_forward_relations_after_postposed_clause(
        tokens,
        &candidates,
        &relations,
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
    if is_coordination_conjunction(candidate.left.text) {
        return None;
    }
    let raw_subject_readings =
        crate::morph::prefer_project_analyses(analyses_for_token(subject_index));
    let predicate_readings = project_finite_copula_over_byl_noun_homonym(
        project_predicate_readings_for_explicit_pronoun_subject(
            &raw_subject_readings,
            analyses_for_token(predicate_index),
        ),
    );
    if candidate.blockers.is_empty()
        && let Some((head, readings)) = demonstrative_genitive_subject_head(
            tokens, subject_index, predicate_index, &predicate_readings, analyses_for_token,
        )
    {
        let recovered = SyntaxRelationCandidate {
            kind: SyntaxRelationKind::SubjectPredicate,
            left: tokens[head].clone(),
            right: candidate.right.clone(),
            span: Span::new(tokens[head].span.start, candidate.right.span.end),
            confidence: candidate.confidence,
            blockers: candidate.blockers.clone(),
        };
        return build_subject_predicate_relation(
            &recovered, head, tokens[head].clone(), readings,
            predicate_index, candidate.right.clone(), predicate_readings,
        );
    }
    let subject_readings = if readings_prove_predicate_role(&predicate_readings)
        && predicate_allows_contextual_subject_projection(&predicate_readings)
        && contextual_subject_projection_is_safe(
            tokens,
            subject_index,
            &raw_subject_readings,
        )
    {
        project_subject_analyses(&candidate.left, raw_subject_readings)
    } else {
        raw_subject_readings
    };
    if !readings_prove_nominative_subject(&subject_readings, &predicate_readings)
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
    let predicate_readings = if candidate.blockers.is_empty() {
        project_predicate_readings_for_explicit_nominal_subject(&subject_readings, predicate_readings)
    } else {
        predicate_readings
    };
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
    if subject_is_split_causal_clause_marker(tokens, subject_index, analyses_for_token) {
        return false;
    }
    if subject_is_instrumental_measurement_tail(tokens, subject_index, analyses_for_token) {
        return false;
    }
    if subject_candidate_has_prepositional_homonym(
        tokens, subject_index, predicate_index, subject_readings, analyses_for_token,
    ) {
        return false;
    }
    if subject_has_competing_indeclinable_genitive_attachment(
        tokens,
        subject_index,
        predicate_index,
        analyses_for_token,
    ) {
        return false;
    }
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
    if previous.kind == TokenKind::Word {
        if crate::morph::is_known_russian_preposition(previous.text) {
            return false;
        }
        if is_coordination_conjunction(previous.text)
            && !is_sentence_initial(tokens, previous_index)
            && !subject_follows_initial_da_i_prefix(tokens, previous_index, subject_index)
        {
            return false;
        }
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

// In a split causal conjunction ("потому, что"), "что" is a
// subordinator, not the nominative interrogative pronoun. Keep the
// restriction local: other uses of "что" can be genuine subjects.
fn subject_is_split_causal_clause_marker(
    tokens: &[Token<'_>],
    subject_index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    if lower_ru(tokens[subject_index].text) != "что"
        || !analyses_for_token(subject_index)
            .iter()
            .any(|a| a.pos == crate::morph::PartOfSpeech::Conjunction)
    {
        return false;
    }
    let Some(comma_index) = previous_non_space_token(tokens, subject_index) else {
        return false;
    };
    if tokens[comma_index].kind != TokenKind::Punctuation
        || tokens[comma_index].text != ","
        || !tokens[comma_index + 1..subject_index]
            .iter()
            .all(|t| t.kind == TokenKind::Whitespace && whitespace_blockers(t.text).is_empty())
    {
        return false;
    }
    previous_non_space_token(tokens, comma_index).is_some_and(|index| {
        tokens[index].kind == TokenKind::Word
            && lower_ru(tokens[index].text) == "потому"
            && tokens[index + 1..comma_index]
                .iter()
                .all(|t| t.kind == TokenKind::Whitespace && whitespace_blockers(t.text).is_empty())
    })
}
