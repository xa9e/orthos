fn subject_predicate_replacement(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> Option<String> {
    let form = subject_predicate_form(ctx, edge)?;
    Some(replace_token_inside_span(ctx.text, edge.span, edge.right.token.span, &form))
}

/// Pronoun agreement across a modal particle is an inferred role. Offer
/// the exact verb to an editor, but never let this newly recovered edge
/// authorize a bulk correction of the verb or the surrounding phrase.
fn modal_predicate_review(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> Option<Issue> {
    use crate::syntax::{DiagnosticConflict, DiagnosticProof};

    if edge.kind != AgreementGraphEdgeKind::SubjectPredicate
        || !(edge.left.token_index.get() + 1..edge.right.token_index.get())
            .any(|i| crate::syntax::modal_li_at(ctx.tokens(), i))
    {
        return None;
    }

    let verb = &edge.right.token;
    let form = subject_predicate_form(ctx, edge);
    let mut proof = agreement_edge_proof(edge).for_editor_review(edge.span, ctx.text);
    if let Some(replacement) = &form {
        proof = proof.with_conflict(DiagnosticConflict {
            kind: DiagnosticProof::REVIEW_MODAL_PREDICATE.to_owned(),
            expected: vec![replacement.clone()],
            observed: vec![verb.text.to_owned()],
            span: verb.span,
        });
    }
    let mut issue = mk_issue(rule, ctx, verb.span, message.to_owned(), form);
    issue.proof = Some(proof);
    Some(issue)
}

fn subject_predicate_form(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> Option<String> {
    if edge.kind == AgreementGraphEdgeKind::SubjectPredicate
        && subject_has_conflicting_modifier(ctx, edge)
    {
        return None;
    }
    let mut candidates = BTreeSet::new();

    for observed in edge.right.analyses.iter().filter(|analysis| {
        is_finite_agreeing_verb(analysis) || is_inflectable_short_predicate(analysis)
    }) {
        let Some(expected) = expected_subject_predicate_form(&edge.left.analyses, observed) else {
            continue;
        };
        for candidate in ctx.morph.analyses_for_lemma(&observed.lemma) {
            if !analysis_matches_predicate_target(&candidate, observed, expected) {
                continue;
            }
            if !edge.left.analyses.iter().any(|subject| {
                crate::morph::subject_predicate_agreement_check(subject, &candidate).compatibility
                    == crate::morph::MorphCompatibility::Compatible
            }) {
                continue;
            }
            candidates.insert(match_case(edge.right.token.text, &candidate.form));
        }
    }

    let candidates = prefer_e_yo_variant(edge.right.token.text, candidates);
    if candidates.len() != 1 {
        return None;
    }
    candidates.into_iter().next()
}

/// «Появились яркие пятно» can be fixed at the noun instead. The
/// mismatch is real, but its head is not a reliable inflection target.
fn subject_has_conflicting_modifier(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    let head = edge.left.token_index;
    if ctx.fact_store().agreement_graph().edges_for_token(head).any(|modifier| {
        modifier.kind == AgreementGraphEdgeKind::ModifierHead
            && modifier.right.token_index == head
            && modifier.is_conflict()
    }) {
        return true;
    }

    // An ambiguous adjective may have no independent edge. A reading
    // supporting the verb but not the noun still vetoes an automatic edit.
    let previous = preceding_subject_readings(ctx, edge);
    previous.iter().any(|a| nominative_modifier_supports_predicate(a, edge))
        && !previous.iter().any(|a| {
            a.pos.can_modify_noun()
                && edge.left.analyses.iter().any(|n| crate::morph::can_agree_as_adj_noun(a, n))
        })
}

fn nominative_modifier_supports_predicate(
    adj: &crate::morph::MorphAnalysis,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    adj.pos.can_modify_noun()
        && adj.features.case == Some(crate::morph::Case::Nominative)
        && edge.right.analyses.iter().any(|verb| same_known_number_and_gender(adj, verb))
}

fn prefer_e_yo_variant(observed: &str, candidates: BTreeSet<String>) -> BTreeSet<String> {
    if candidates.len() <= 1 {
        return candidates;
    }
    let normalized = candidates
        .iter()
        .map(|candidate| lower_ru(candidate).replace('ё', "е"))
        .collect::<BTreeSet<_>>();
    if normalized.len() != 1 {
        return candidates;
    }
    let observed_uses_yo = observed.chars().any(|ch| matches!(ch, 'ё' | 'Ё'));
    let preferred = candidates
        .iter()
        .filter(|candidate| {
            candidate.chars().any(|ch| matches!(ch, 'ё' | 'Ё')) == observed_uses_yo
        })
        .cloned()
        .collect::<BTreeSet<_>>();
    if preferred.len() == 1 { preferred } else { candidates }
}

fn coordinated_subject_predicate_replacement(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
    issue_span: Span,
) -> Option<String> {
    let mut candidates = BTreeSet::new();
    for observed in edge.right.analyses.iter().filter(|analysis| {
        is_finite_agreeing_verb(analysis) || is_inflectable_short_predicate(analysis)
    }) {
        let expected = expected_coordinated_predicate_form(observed)?;
        for candidate in ctx.morph.analyses_for_lemma(&observed.lemma) {
            if analysis_matches_predicate_target(&candidate, observed, expected) {
                candidates.insert(match_case(edge.right.token.text, &candidate.form));
            }
        }
    }
    if candidates.len() != 1 {
        return None;
    }
    Some(replace_token_inside_span(
        ctx.text,
        issue_span,
        edge.right.token.span,
        &candidates.into_iter().next()?,
    ))
}

fn expected_coordinated_predicate_form(
    observed: &crate::morph::MorphAnalysis,
) -> Option<ExpectedPredicateForm> {
    let person = if is_finite_agreeing_verb(observed) {
        match observed.features.tense? {
            crate::morph::Tense::Past => None,
            crate::morph::Tense::Present | crate::morph::Tense::Future => {
                Some(observed.features.person?)
            }
        }
    } else if is_inflectable_short_predicate(observed) {
        None
    } else {
        return None;
    };
    Some(ExpectedPredicateForm {
        number: crate::morph::Number::Plural,
        gender: None,
        person,
    })
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct ExpectedPredicateForm {
    number: crate::morph::Number,
    gender: Option<crate::morph::Gender>,
    person: Option<crate::morph::Person>,
}

fn expected_subject_predicate_form(
    subjects: &[crate::morph::MorphAnalysis],
    observed: &crate::morph::MorphAnalysis,
) -> Option<ExpectedPredicateForm> {
    let signatures = subjects
        .iter()
        .map(crate::morph::subject_agreement_signature)
        .collect::<Vec<_>>();
    let number = unique_value(signatures.iter().map(|signature| signature.number))?;
    let (gender, person) = if is_finite_agreeing_verb(observed) {
        match observed.features.tense? {
            crate::morph::Tense::Past => {
                let gender = match number {
                    crate::morph::Number::Singular => {
                        Some(unique_value(signatures.iter().map(|signature| signature.gender))?)
                    }
                    crate::morph::Number::Plural => None,
                };
                (gender, None)
            }
            crate::morph::Tense::Present | crate::morph::Tense::Future => {
                let person = unique_value(signatures.iter().map(|signature| signature.person))?;
                (None, Some(person))
            }
        }
    } else if is_inflectable_short_predicate(observed) {
        let gender = match number {
            crate::morph::Number::Singular => {
                Some(unique_value(signatures.iter().map(|signature| signature.gender))?)
            }
            crate::morph::Number::Plural => None,
        };
        (gender, None)
    } else {
        return None;
    };
    Some(ExpectedPredicateForm {
        number,
        gender,
        person,
    })
}

fn analysis_matches_predicate_target(
    candidate: &crate::morph::MorphAnalysis,
    observed: &crate::morph::MorphAnalysis,
    expected: ExpectedPredicateForm,
) -> bool {
    if candidate.lemma != observed.lemma
        || candidate.pos != observed.pos
        || candidate.features.number != Some(expected.number)
        || expected
            .gender
            .is_some_and(|gender| candidate.features.gender != Some(gender))
        || expected
            .person
            .is_some_and(|person| candidate.features.person != Some(person))
        || !same_dictionary_ref_for_agreement(candidate.lemma_id.as_ref(), observed.lemma_id.as_ref())
        || !same_dictionary_ref_for_agreement(candidate.paradigm_id.as_ref(), observed.paradigm_id.as_ref())
        || !same_dictionary_ref_for_agreement(candidate.source_id.as_ref(), observed.source_id.as_ref())
        || !same_inflection_variant_tags(candidate, observed)
        || lower_ru(&candidate.form) == lower_ru(&observed.form)
    {
        return false;
    }

    if is_finite_agreeing_verb(observed) {
        return is_finite_agreeing_verb(candidate)
            && candidate.features.tense == observed.features.tense
            && same_if_known_for_agreement(candidate.features.aspect, observed.features.aspect)
            && same_if_known_for_agreement(candidate.features.mood, observed.features.mood)
            && same_if_known_for_agreement(candidate.features.voice, observed.features.voice)
            && same_if_known_for_agreement(
                candidate.features.verb_form,
                observed.features.verb_form,
            );
    }

    is_inflectable_short_predicate(observed)
        && is_inflectable_short_predicate(candidate)
        && candidate.features.adjective_form == observed.features.adjective_form
        && candidate.features.degree == observed.features.degree
        && same_if_known_for_agreement(candidate.features.aspect, observed.features.aspect)
        && same_if_known_for_agreement(candidate.features.voice, observed.features.voice)
        && same_if_known_for_agreement(candidate.features.tense, observed.features.tense)
}

fn is_inflectable_short_predicate(analysis: &crate::morph::MorphAnalysis) -> bool {
    matches!(
        analysis.pos,
        crate::morph::PartOfSpeech::Adjective | crate::morph::PartOfSpeech::Participle
    ) && analysis.supports_subject_predicate_agreement()
}

fn is_finite_agreeing_verb(analysis: &crate::morph::MorphAnalysis) -> bool {
    analysis.pos == crate::morph::PartOfSpeech::Verb
        && analysis.features.tense.is_some()
        && analysis.features.mood != Some(crate::morph::Mood::Imperative)
        && !matches!(
            analysis.features.verb_form,
            Some(crate::morph::VerbForm::Infinitive)
        )
}
