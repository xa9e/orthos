fn postposed_modified_subject_predicate_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    postposed_modified_subject_predicate_relations_for_modifier_range(
        tokens,
        1,
        2,
        analyses_for_token,
    )
}

fn postposed_modified_subject_predicate_relations_for_modifier_range<'a>(
    tokens: &[Token<'a>],
    min_modifiers: usize,
    max_modifiers: usize,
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
        let raw_predicate_readings = analyses_for_token(predicate_index);

        for modifier_count in min_modifiers..=max_modifiers {
            let Some(structural) = nominal_group_from_start(tokens, group_start, modifier_count)
            else {
                continue;
            };
            let Some(group) = resolve_nominal_group_roles(structural, analyses_for_token) else {
                continue;
            };
            let subject_index = group.head().structural().token_index.get();
            let raw_subject_readings = analyses_for_token(subject_index);
            let Some(predicate_readings) =
                project_postposed_predicate_analyses(raw_predicate_readings.clone()).or_else(|| {
                    project_finite_copula_for_subject_context(
                        raw_predicate_readings.clone(),
                        &raw_subject_readings,
                    )
                })
            else {
                continue;
            };
            let intransitive_subject_lock =
                intransitive_predicate_locks_postposed_subject(&predicate_readings);
            let subject_readings = if predicate_is_finite_copula(&predicate_readings) {
                group.head().analyses().to_vec()
            } else if intransitive_subject_lock {
                project_nominative_postposed_modified_subject(&raw_subject_readings)
            } else {
                raw_subject_readings
            };
            let subject_is_proven = if intransitive_subject_lock {
                !subject_readings.is_empty()
            } else {
                readings_prove_simple_postposed_subject(&subject_readings, &predicate_readings)
            };
            let modifiers_are_safe =
                resolved_postposed_subject_modifiers_are_safe(&group) || intransitive_subject_lock;
            if !subject_is_proven
                || !modifiers_are_safe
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

fn project_nominative_postposed_modified_subject(
    analyses: &[crate::morph::MorphAnalysis],
) -> Vec<crate::morph::MorphAnalysis> {
    crate::morph::prefer_project_analyses(analyses.to_vec())
        .into_iter()
        .filter(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Noun | crate::morph::PartOfSpeech::Pronoun
            ) && analysis.features.case == Some(crate::morph::Case::Nominative)
        })
        .collect()
}

fn intransitive_predicate_locks_postposed_subject(
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Verb
                && analysis.supports_subject_predicate_agreement()
                && analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::Intransitive)
                && !analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::Transitive)
        })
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
