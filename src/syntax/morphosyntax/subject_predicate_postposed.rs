fn postposed_subject_predicate_relation<'a>(
    tokens: &[Token<'a>],
    candidate: &SyntaxRelationCandidate<'a>,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Option<MorphosyntacticRelation<'a>> {
    let predicate_index = token_index_by_span(tokens, candidate.left.span)?;
    let subject_index = token_index_by_span(tokens, candidate.right.span)?;
    let predicate_readings = analyses_for_token(predicate_index);
    let subject_readings = analyses_for_token(subject_index);
    if !readings_prove_simple_postposed_subject(&subject_readings)
        || !postposed_subject_context_is_safe(
            tokens,
            predicate_index,
            subject_index,
            analyses_for_token,
        )
    {
        return None;
    }
    let predicate_readings = project_postposed_predicate_analyses(predicate_readings)?;
    build_subject_predicate_relation(
        candidate,
        subject_index,
        candidate.right.clone(),
        subject_readings,
        predicate_index,
        candidate.left.clone(),
        predicate_readings,
    )
}

fn readings_prove_simple_postposed_subject(
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Noun | crate::morph::PartOfSpeech::Pronoun
            ) && analysis.features.case == Some(crate::morph::Case::Nominative)
        })
}

fn project_postposed_predicate_analyses(
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Option<Vec<crate::morph::MorphAnalysis>> {
    if analyses.is_empty() || analyses.iter().any(|analysis| !is_predicate_analysis(analysis)) {
        return None;
    }
    let projected = analyses
        .into_iter()
        .filter(|analysis| analysis.features.mood != Some(crate::morph::Mood::Imperative))
        .collect::<Vec<_>>();
    (!projected.is_empty()).then_some(projected)
}

fn postposed_subject_context_is_safe(
    tokens: &[Token<'_>],
    predicate_index: usize,
    subject_index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let previous = previous_non_space_token(tokens, predicate_index);
    if previous.is_some_and(|index| {
        tokens[index].kind == TokenKind::Word
            && (is_coordination_conjunction(tokens[index].text)
                || crate::morph::is_known_russian_preposition(tokens[index].text))
    }) {
        return false;
    }

    let Some(next_index) = next_word_token(tokens, subject_index) else {
        return true;
    };
    if !only_whitespace_between(tokens, subject_index, next_index) {
        return true;
    }
    let next_readings = analyses_for_token(next_index);
    !next_readings.iter().any(|analysis| {
        matches!(
            analysis.pos,
            crate::morph::PartOfSpeech::Noun
                | crate::morph::PartOfSpeech::Pronoun
                | crate::morph::PartOfSpeech::Adjective
                | crate::morph::PartOfSpeech::Participle
        )
    })
}

fn postposed_modified_subject_predicate_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut relations = Vec::new();
    for predicate_index in 0..tokens.len() {
        if tokens[predicate_index].kind != TokenKind::Word {
            continue;
        }
        let Some(group_start) = following_word_after_plain_gap(tokens, predicate_index) else {
            continue;
        };
        let Some(predicate_readings) = project_postposed_predicate_analyses(
            analyses_for_token(predicate_index),
        ) else {
            continue;
        };

        for modifier_count in 1..=2 {
            let Some(structural) = nominal_group_from_start(tokens, group_start, modifier_count)
            else {
                continue;
            };
            let Some(group) = resolve_nominal_group_roles(structural, analyses_for_token) else {
                continue;
            };
            let subject_index = group.head().structural().token_index.get();
            let subject_readings = analyses_for_token(subject_index);
            if !readings_prove_simple_postposed_subject(&subject_readings)
                || !resolved_postposed_subject_modifiers_are_safe(&group)
                || !postposed_subject_context_is_safe(
                    tokens,
                    predicate_index,
                    subject_index,
                    analyses_for_token,
                )
            {
                continue;
            }

            let structural = group.structural();
            let blockers = merge_blockers(
                gap_blockers_after(tokens, predicate_index),
                structural.blockers.clone(),
            );
            let candidate = SyntaxRelationCandidate {
                kind: SyntaxRelationKind::SubjectPredicate,
                left: tokens[predicate_index].clone(),
                right: group.head().structural().token.clone(),
                span: Span::new(tokens[predicate_index].span.start, structural.span.end),
                confidence: confidence_from_blockers(&blockers),
                blockers,
            };
            if let Some(relation) = build_subject_predicate_relation(
                &candidate,
                subject_index,
                group.head().structural().token.clone(),
                subject_readings,
                predicate_index,
                tokens[predicate_index].clone(),
                predicate_readings.clone(),
            ) {
                relations.push(relation);
            }
        }
    }
    relations
}

fn resolved_postposed_subject_modifiers_are_safe(
    group: &ResolvedNominalGroupCandidate<'_>,
) -> bool {
    group.modifiers().iter().all(|modifier| {
        !modifier.analyses().is_empty()
            && modifier.analyses().iter().all(|analysis| {
                matches!(
                    analysis.pos,
                    crate::morph::PartOfSpeech::Adjective
                        | crate::morph::PartOfSpeech::Participle
                )
            })
            && agreement_check_for_analyses(
                crate::morph::AgreementRelationKind::AdjectiveNoun,
                modifier.analyses(),
                group.head().analyses(),
            )
            .compatibility
                == crate::morph::MorphCompatibility::Compatible
    })
}
