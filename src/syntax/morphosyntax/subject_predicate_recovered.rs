fn recovered_forward_relations_after_postposed_clause<'a>(
    tokens: &[Token<'a>],
    candidates: &[SyntaxRelationCandidate<'a>],
    existing: &[MorphosyntacticRelation<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    candidates
        .iter()
        .filter_map(|candidate| {
            recovered_forward_relation_after_postposed_clause(
                tokens,
                candidate,
                existing,
                analyses_for_token,
            )
        })
        .collect()
}

fn recovered_forward_relation_after_postposed_clause<'a>(
    tokens: &[Token<'a>],
    candidate: &SyntaxRelationCandidate<'a>,
    existing: &[MorphosyntacticRelation<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Option<MorphosyntacticRelation<'a>> {
    let subject_index = token_index_by_span(tokens, candidate.left.span)?;
    let predicate_index = token_index_by_span(tokens, candidate.right.span)?;
    if existing.iter().any(|relation| {
        relation.kind == MorphosyntacticRelationKind::SubjectPredicateAgreement
            && relation.governor.token_index.get() == subject_index
            && relation.dependent.token_index.get() == predicate_index
    }) {
        return None;
    }

    let previous_subject_index = previous_word_token(tokens, subject_index)?;
    let preceding_postposed_clause = existing.iter().any(|relation| {
        relation.kind == MorphosyntacticRelationKind::SubjectPredicateAgreement
            && relation.governor.role == MorphosyntacticRole::Subject
            && relation.dependent.role == MorphosyntacticRole::Predicate
            && relation.governor.token_index.get() == previous_subject_index
            && relation.dependent.token_index.get() < previous_subject_index
            && relation.is_actionable()
            && !relation.is_confident_rejection()
    });
    if !preceding_postposed_clause {
        return None;
    }

    let subject_readings = crate::morph::prefer_project_analyses(analyses_for_token(subject_index));
    let predicate_readings = project_predicate_readings_for_explicit_pronoun_subject(
        &subject_readings,
        analyses_for_token(predicate_index),
    );
    if !readings_prove_nominative_subject(&subject_readings, &predicate_readings) {
        return None;
    }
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
