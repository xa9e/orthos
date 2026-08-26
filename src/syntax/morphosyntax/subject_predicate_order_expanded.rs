/// Builds only the additional high-confidence subject-predicate relations used
/// by the order-expanded detector. These relations deliberately stay outside
/// the shared `MorphosyntaxDocument`, so the older basic rule does not silently
/// acquire a broader matching surface.
pub(crate) fn subject_predicate_order_expanded_edges<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
    islands: &SyntacticIslandMap,
) -> Vec<AgreementGraphEdge<'a>> {
    let mut relations = postposed_modified_subject_predicate_relations_for_modifier_range(
        tokens,
        3,
        4,
        analyses_for_token,
    );
    relations.extend(reverse_bounded_personal_pronoun_relations(
        tokens,
        analyses_for_token,
    ));
    relations.extend(genitive_dependent_lexical_subject_predicate_relations(
        tokens,
        analyses_for_token,
    ));
    dedup_relations(&mut relations);
    relations
        .iter()
        .filter_map(|relation| agreement_edge_from_relation(relation, islands))
        .collect()
}

/// Accepts `finite + one transparent particle/adverb + personal nominative`.
/// The explicit personal pronoun resolves the postverbal subject role; no
/// generic reverse dependency search is attempted.
fn reverse_bounded_personal_pronoun_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut out = Vec::new();
    for window_start in 0..tokens.len().saturating_sub(4) {
        let window = &tokens[window_start..window_start + 5];
        let [predicate, first_gap, middle, second_gap, subject] = window else {
            continue;
        };
        if predicate.kind != TokenKind::Word
            || first_gap.kind != TokenKind::Whitespace
            || middle.kind != TokenKind::Word
            || second_gap.kind != TokenKind::Whitespace
            || subject.kind != TokenKind::Word
            || !whitespace_blockers(first_gap.text).is_empty()
            || !whitespace_blockers(second_gap.text).is_empty()
        {
            continue;
        }
        let predicate_index = window_start;
        let middle_index = window_start + 2;
        let subject_index = window_start + 4;
        let subject_readings = project_subject_analyses(
            subject,
            analyses_for_token(subject_index),
        );
        if !readings_prove_explicit_personal_subject(&subject_readings)
            || !transparent_subject_predicate_middle(&analyses_for_token(middle_index))
        {
            continue;
        }
        let predicate_readings = proven_finite_predicate_readings(
            analyses_for_token(predicate_index),
            &subject_readings,
        );
        if predicate_readings.is_empty()
            || !readings_prove_nominative_subject(&subject_readings, &predicate_readings)
            || !postposed_subject_context_is_safe(
                tokens,
                predicate_index,
                subject_index,
                analyses_for_token,
            )
        {
            continue;
        }
        let candidate = SyntaxRelationCandidate {
            kind: SyntaxRelationKind::SubjectPredicate,
            left: predicate.clone(),
            right: subject.clone(),
            span: Span::new(predicate.span.start, subject.span.end),
            confidence: SyntaxConfidence::Strong,
            blockers: Vec::new(),
        };
        if let Some(relation) = build_subject_predicate_relation(
            &candidate,
            subject_index,
            subject.clone(),
            subject_readings,
            predicate_index,
            predicate.clone(),
            predicate_readings,
        ) {
            out.push(relation);
        }
    }
    out
}

/// Extends the existing proven `NOM head + GEN dependent` shape from finite
/// copulas to lexical finite predicates only when every surviving predicate
/// reading is explicitly intransitive. This keeps direct-object ambiguity out.
fn genitive_dependent_lexical_subject_predicate_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut out = Vec::new();
    for subject_index in 0..tokens.len() {
        if tokens[subject_index].kind != TokenKind::Word {
            continue;
        }
        let Some(dependent_index) = following_word_after_plain_gap(tokens, subject_index) else {
            continue;
        };
        let Some(predicate_index) = following_word_after_plain_gap(tokens, dependent_index) else {
            continue;
        };
        let blockers = merge_blockers(
            gap_blockers_after(tokens, subject_index),
            gap_blockers_after(tokens, dependent_index),
        );
        if !blockers.is_empty() {
            continue;
        }
        let subject_readings = project_subject_analyses(
            &tokens[subject_index],
            analyses_for_token(subject_index),
        );
        if subject_readings.is_empty()
            || !genitive_dependent_is_proven(
                &subject_readings,
                &analyses_for_token(dependent_index),
            )
        {
            continue;
        }
        let predicate_readings = proven_finite_predicate_readings(
            analyses_for_token(predicate_index),
            &subject_readings,
        );
        if predicate_readings.is_empty()
            || predicate_is_finite_copula(&predicate_readings)
            || !intransitive_predicate_locks_postposed_subject(&predicate_readings)
            || !readings_prove_nominative_subject(&subject_readings, &predicate_readings)
            || !genitive_dependent_subject_context_is_safe(
                tokens,
                subject_index,
                predicate_index,
                &subject_readings,
                analyses_for_token,
            )
        {
            continue;
        }
        let candidate = SyntaxRelationCandidate {
            kind: SyntaxRelationKind::SubjectPredicate,
            left: tokens[subject_index].clone(),
            right: tokens[predicate_index].clone(),
            span: Span::new(tokens[subject_index].span.start, tokens[predicate_index].span.end),
            confidence: SyntaxConfidence::Strong,
            blockers,
        };
        if let Some(relation) = build_subject_predicate_relation(
            &candidate,
            subject_index,
            tokens[subject_index].clone(),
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
