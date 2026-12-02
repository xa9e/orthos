fn prepositional_scope_subject_predicate_edges<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    scopes: &[PrepositionalScopeGroup<'a>],
    islands: &SyntacticIslandMap,
) -> Vec<AgreementGraphEdge<'a>> {
    let mut out = Vec::new();
    for scope in scopes.iter().filter(|scope| scope.is_actionable()) {
        let preposition_index = scope.preposition_token.get();
        let Some(subject_index) = previous_word_token(tokens, preposition_index) else {
            continue;
        };
        if matches!(
            marker_kind_for(lower_ru(tokens[subject_index].text).as_str()),
            ClauseMarkerKind::Subordinator | ClauseMarkerKind::RelativePronoun
        ) {
            continue;
        }
        if !only_whitespace_between(tokens, subject_index, preposition_index)
            || !gap_blockers_after(tokens, subject_index).is_empty()
        {
            continue;
        }
        let scope_end = scope.nominal_group.structural().end_token();
        let Some((predicate_index, predicate_readings)) = predicate_after_prepositional_scope(
            tokens,
            ambiguity,
            scope_end,
        ) else {
            continue;
        };
        let subject_readings = project_subject_analyses(
            &tokens[subject_index],
            ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(subject_index))
                .to_vec(),
        );
        if capitalized_fixed_nominal_tail_is_unsafe(tokens, subject_index, &subject_readings)
            || !scope_subject_is_proven(&subject_readings, &predicate_readings)
            || !adjacent_subject_context_is_safe(
                tokens,
                subject_index,
                predicate_index,
                &subject_readings,
                &|token_index| {
                    ambiguity
                        .analyses_for_token(crate::analysis::TokenIndex::new(token_index))
                        .to_vec()
                },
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
            blockers: Vec::new(),
        };
        let Some(relation) = build_subject_predicate_relation(
            &candidate,
            subject_index,
            tokens[subject_index].clone(),
            subject_readings,
            predicate_index,
            tokens[predicate_index].clone(),
            predicate_readings,
        ) else {
            continue;
        };
        if let Some(edge) = agreement_edge_from_relation(&relation, islands) {
            out.push(edge);
        }
    }
    out
}

fn capitalized_fixed_nominal_tail_is_unsafe(
    tokens: &[Token<'_>],
    subject_index: usize,
    subject_readings: &[crate::morph::MorphAnalysis],
) -> bool {
    if is_sentence_initial(tokens, subject_index)
        || !tokens[subject_index]
            .text
            .chars()
            .next()
            .is_some_and(char::is_uppercase)
        || subject_readings.is_empty()
    {
        return false;
    }
    subject_readings.iter().all(|analysis| {
        analysis.pos == crate::morph::PartOfSpeech::Noun
            && analysis.features.normalized_tags.contains("fixd")
    })
}

fn predicate_after_prepositional_scope(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    scope_end: usize,
) -> Option<(usize, Vec<crate::morph::MorphAnalysis>)> {
    let first_index = following_word_after_plain_gap(tokens, scope_end)?;
    if !gap_blockers_after(tokens, scope_end).is_empty() {
        return None;
    }
    let first_readings = project_finite_copula_over_byl_noun_homonym(
        ambiguity
            .analyses_for_token(crate::analysis::TokenIndex::new(first_index))
            .to_vec(),
    );
    if readings_prove_predicate_role(&first_readings) {
        return Some((first_index, first_readings));
    }
    if !transparent_subject_predicate_middle(&first_readings) {
        return None;
    }
    let predicate_index = following_word_after_plain_gap(tokens, first_index)?;
    if !gap_blockers_after(tokens, first_index).is_empty() {
        return None;
    }
    let predicate_readings = project_finite_copula_over_byl_noun_homonym(
        ambiguity
            .analyses_for_token(crate::analysis::TokenIndex::new(predicate_index))
            .to_vec(),
    );
    readings_prove_predicate_role(&predicate_readings)
        .then_some((predicate_index, predicate_readings))
}

fn scope_subject_is_proven(
    subject_readings: &[crate::morph::MorphAnalysis],
    predicate_readings: &[crate::morph::MorphAnalysis],
) -> bool {
    if subject_readings.is_empty() || predicate_readings.is_empty() {
        return false;
    }
    if subject_readings
        .iter()
        .all(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative))
    {
        return true;
    }
    readings_prove_nominative_subject(subject_readings, predicate_readings)
        && predicate_readings.iter().all(|analysis| {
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

/// In "отец с сыном отправились" the instrumental companion may
/// participate in a plural subject. Do not reject number agreement on
/// the singular head alone, and do not manufacture a plural inflection
/// of that head. Singular agreement remains checked normally.
fn scope_allows_comitative_subject(
    scope: &PrepositionalScopeGroup<'_>,
    edge: &AgreementGraphEdge<'_>,
) -> bool {
    use crate::morph::{Animacy, Case, Mood, Number, PartOfSpeech, Person, Tense};
    if lower_ru(scope.preposition.text) != "с"
        || scope.governed_cases.as_slice() != [Case::Instrumental]
    {
        return false;
    }
    let animate_singular_noun = |readings: &[crate::morph::MorphAnalysis], case| {
        !readings.is_empty() && readings.iter().all(|a| {
            a.pos == PartOfSpeech::Noun
                && a.features.animacy == Some(Animacy::Animate)
                && a.features.number == Some(Number::Singular)
                && a.features.case == Some(case)
        })
    };
    let companion = crate::morph::prefer_project_analyses(
        scope.nominal_group.head().analyses().to_vec(),
    );
    animate_singular_noun(&edge.left.analyses, Case::Nominative)
        && animate_singular_noun(&companion, Case::Instrumental)
        && !edge.right.analyses.is_empty()
        && edge.right.analyses.iter().all(|a| {
            a.pos == PartOfSpeech::Verb
                && a.supports_subject_predicate_agreement()
                && a.features.number == Some(Number::Plural)
                && a.features.mood != Some(Mood::Imperative)
                && (a.features.tense == Some(Tense::Past)
                    || a.features.person == Some(Person::Third))
        })
}

/// Apply the same local role evidence to all matching subject-predicate
/// edges, including the independently generated clause-candidate edge.
/// Deduplication must not discard a blocker just because that edge was
/// inserted before the prepositional-scope edge.
fn suppress_comitative_subject_conflicts(
    edges: &mut [AgreementGraphEdge<'_>],
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    scopes: &[PrepositionalScopeGroup<'_>],
) {
    for scope in scopes.iter().filter(|scope| scope.is_actionable()
        && lower_ru(scope.preposition.text) == "с"
        && scope.governed_cases.as_slice() == [crate::morph::Case::Instrumental])
    {
        let preposition = scope.preposition_token.get();
        let Some(subject) = previous_word_token(tokens, preposition) else {
            continue;
        };
        if !only_whitespace_between(tokens, subject, preposition)
            || !gap_blockers_after(tokens, subject).is_empty()
        {
            continue;
        }
        let Some((predicate, _)) = predicate_after_prepositional_scope(
            tokens, ambiguity, scope.nominal_group.structural().end_token(),
        ) else {
            continue;
        };
        for edge in edges.iter_mut().filter(|edge| {
            edge.kind == AgreementGraphEdgeKind::SubjectPredicate
                && edge.left.token_index.get() == subject
                && edge.right.token_index.get() == predicate
                && edge.is_conflict()
        }) {
            if scope_allows_comitative_subject(scope, edge) {
                edge.blockers.push(SuppressionReason::CompetingSubjectRole);
                finalize_edge_safety(edge);
            }
        }
    }
}
