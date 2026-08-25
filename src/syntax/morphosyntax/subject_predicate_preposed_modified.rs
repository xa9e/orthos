fn preposed_modified_subject_predicate_relations<'a>(
    tokens: &[Token<'a>],
    existing_relations: &[MorphosyntacticRelation<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut out = Vec::new();
    for structural in short_nominal_group_candidates(tokens, 2) {
        if !structural.is_actionable() {
            continue;
        }
        let Some(group) = resolve_nominal_group_roles(structural, analyses_for_token) else {
            continue;
        };
        let subject_index = group.head().structural().token_index.get();
        let Some(predicate_index) = following_word_after_plain_gap(tokens, subject_index) else {
            continue;
        };
        if existing_subject_predicate_relation(
            existing_relations,
            subject_index,
            predicate_index,
        ) {
            continue;
        }
        let blockers = merge_blockers(
            group.structural().blockers.clone(),
            gap_blockers_after(tokens, subject_index),
        );
        if !blockers.is_empty() {
            continue;
        }

        let predicate_readings = project_finite_copula_over_byl_noun_homonym(
            analyses_for_token(predicate_index),
        );
        if !readings_prove_predicate_role(&predicate_readings) {
            continue;
        }
        let subject_readings = modified_subject_head_analyses(&group);
        if !modified_subject_head_is_proven(&subject_readings, &predicate_readings)
            || !preposed_modified_subject_context_is_safe(
                tokens,
                &group,
                predicate_index,
                &subject_readings,
                analyses_for_token,
            )
        {
            continue;
        }

        let candidate = SyntaxRelationCandidate {
            kind: SyntaxRelationKind::SubjectPredicate,
            left: group.head().structural().token.clone(),
            right: tokens[predicate_index].clone(),
            span: Span::new(group.structural().span.start, tokens[predicate_index].span.end),
            confidence: SyntaxConfidence::Strong,
            blockers,
        };
        if let Some(relation) = build_subject_predicate_relation(
            &candidate,
            subject_index,
            group.head().structural().token.clone(),
            subject_readings,
            predicate_index,
            tokens[predicate_index].clone(),
            predicate_readings,
        ) {
            out.push(relation);
        }
    }
    out
}

fn existing_subject_predicate_relation(
    relations: &[MorphosyntacticRelation<'_>],
    subject_index: usize,
    predicate_index: usize,
) -> bool {
    relations.iter().any(|relation| {
        relation.kind == MorphosyntacticRelationKind::SubjectPredicateAgreement
            && relation.governor.token_index.get() == subject_index
            && relation.dependent.token_index.get() == predicate_index
    })
}

fn modified_subject_head_analyses(
    group: &ResolvedNominalGroupCandidate<'_>,
) -> Vec<crate::morph::MorphAnalysis> {
    group
        .head()
        .analyses()
        .iter()
        .filter(|head| {
            group.modifiers().iter().all(|modifier| {
                modifier.analyses().iter().any(|modifier_analysis| {
                    crate::morph::adj_noun_agreement_check(modifier_analysis, head).compatibility
                        == crate::morph::MorphCompatibility::Compatible
                })
            })
        })
        .cloned()
        .collect()
}

fn modified_subject_head_is_proven(
    subject_readings: &[crate::morph::MorphAnalysis],
    predicate_readings: &[crate::morph::MorphAnalysis],
) -> bool {
    if subject_readings.is_empty() {
        return false;
    }
    if predicate_is_finite_copula(predicate_readings) {
        return readings_prove_nominative_subject(subject_readings, predicate_readings);
    }
    subject_readings
        .iter()
        .all(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative))
}

fn preposed_modified_subject_context_is_safe(
    tokens: &[Token<'_>],
    group: &ResolvedNominalGroupCandidate<'_>,
    predicate_index: usize,
    subject_readings: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let subject_index = group.head().structural().token_index.get();
    if !adjacent_subject_context_is_safe(
        tokens,
        subject_index,
        predicate_index,
        subject_readings,
        analyses_for_token,
    ) {
        return false;
    }
    let group_start = group.structural().start_token();
    let Some(previous_index) = previous_non_space_token(tokens, group_start) else {
        return true;
    };
    if tokens[previous_index].kind != TokenKind::Word {
        return true;
    }
    if crate::morph::is_known_russian_preposition(tokens[previous_index].text) {
        return false;
    }
    !is_coordination_conjunction(tokens[previous_index].text)
        || is_sentence_initial(tokens, previous_index)
}
