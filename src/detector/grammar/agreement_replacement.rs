fn modifier_head_replacement(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> Option<String> {
    if nearby_predicate_supports_observed_modifier(ctx, edge) {
        return None;
    }
    let expected = expected_modifier_form_for_observed_modifier(
        &edge.right.analyses,
        &edge.left.analyses,
    )?;
    // Never repair an agreement edge by breaking an independently
    // established preposition attachment to its observed modifier.
    // A substantivized reading may prevent the longer group from
    // receiving a confident government repair (e.g. "первому").
    if ctx.fact_store().government_frames().iter().any(|frame| {
        frame.kind == GovernmentFrameKind::Preposition
            && frame.confidence.is_actionable()
            && frame.blockers.is_empty()
            && frame.compatibility == crate::morph::MorphCompatibility::Compatible
            && frame.dependent.token.span == edge.left.token.span
            && crate::syntax::syntax_preposition_rejects_case(frame.governor.token.text, expected.case)
    }) {
        return None;
    }
    let mut candidates = BTreeSet::new();

    for observed in &edge.left.analyses {
        if !observed.pos.can_modify_noun() {
            continue;
        }
        for candidate in ctx.morph.analyses_for_lemma(&observed.lemma) {
            if !analysis_matches_modifier_target(&candidate, observed, expected) {
                continue;
            }
            candidates.insert(match_case(edge.left.token.text, &candidate.form));
        }
    }

    if candidates.len() == 1 {
        Some(replace_token_inside_span(
            ctx.text,
            edge.span,
            edge.left.token.span,
            &candidates.into_iter().next()?,
        ))
    } else {
        None
    }
}


fn nearby_predicate_supports_observed_modifier(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    // The predicate can also precede its modified subject. Do not
    // change either agreeing endpoint around a potentially wrong head.
    let head = edge.right.token_index;
    if ctx.fact_store().agreement_graph().edges_for_token(head).any(|subject| {
        subject.kind == AgreementGraphEdgeKind::SubjectPredicate
            && subject.left.token_index == head
            && subject.is_conflict()
            && edge.left.analyses.iter().any(|a| nominative_modifier_supports_predicate(a, subject))
    }) {
        return true;
    }
    let Some(predicate_token) = ctx
        .word_tokens()
        .iter()
        .find(|token| token.span.start >= edge.right.token.span.end)
    else {
        return false;
    };
    let gap = &ctx.text[edge.right.token.span.end..predicate_token.span.start];
    if gap.is_empty()
        || gap.contains(['\n', '\r'])
        || !gap.chars().all(char::is_whitespace)
    {
        return false;
    }
    let predicate_analyses = ctx.morph.analyze(predicate_token.text);
    predicate_analyses.iter().any(|predicate| {
        if !predicate.supports_subject_predicate_agreement() {
            return false;
        }
        let agrees_with_observed_modifier = edge.left.analyses.iter().any(|modifier| {
            modifier.pos.can_modify_noun()
                && same_known_number_and_gender(modifier, predicate)
        });
        let agrees_with_head = edge.right.analyses.iter().any(|head| {
            crate::morph::subject_predicate_agreement_check(head, predicate).compatibility
                == crate::morph::MorphCompatibility::Compatible
        });
        agrees_with_observed_modifier && !agrees_with_head
    })
}

fn same_known_number_and_gender(
    left: &crate::morph::MorphAnalysis,
    right: &crate::morph::MorphAnalysis,
) -> bool {
    let Some(left_number) = left.features.number else {
        return false;
    };
    if right.features.number != Some(left_number) {
        return false;
    }
    match left_number {
        crate::morph::Number::Plural => true,
        crate::morph::Number::Singular => {
            left.features.gender.is_some() && left.features.gender == right.features.gender
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct ExpectedModifierForm {
    case: crate::morph::Case,
    number: crate::morph::Number,
    gender: Option<crate::morph::Gender>,
}

fn expected_modifier_form_for_observed_modifier(
    heads: &[crate::morph::MorphAnalysis],
    modifiers: &[crate::morph::MorphAnalysis],
) -> Option<ExpectedModifierForm> {
    let narrowed = heads
        .iter()
        .filter(|head| {
            modifiers.iter().any(|modifier| {
                modifier.pos.can_modify_noun()
                    && compatible_known_feature(head.features.case, modifier.features.case)
                    && compatible_known_feature(head.features.number, modifier.features.number)
            })
        })
        .cloned()
        .collect::<Vec<_>>();
    if narrowed.is_empty() {
        expected_modifier_form(heads)
    } else {
        expected_modifier_form(&narrowed)
    }
}

fn compatible_known_feature<T: Copy + Eq>(left: Option<T>, right: Option<T>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left == right,
        _ => true,
    }
}

fn expected_modifier_form(heads: &[crate::morph::MorphAnalysis]) -> Option<ExpectedModifierForm> {
    let case = unique_value(heads.iter().map(|analysis| analysis.features.case))?;
    let number = unique_value(heads.iter().map(|analysis| analysis.features.number))?;
    let gender = match number {
        crate::morph::Number::Singular => {
            Some(unique_value(heads.iter().map(|analysis| analysis.features.gender))?)
        }
        crate::morph::Number::Plural => None,
    };
    Some(ExpectedModifierForm {
        case,
        number,
        gender,
    })
}

fn analysis_matches_modifier_target(
    candidate: &crate::morph::MorphAnalysis,
    observed: &crate::morph::MorphAnalysis,
    expected: ExpectedModifierForm,
) -> bool {
    let common = candidate.lemma == observed.lemma
        && candidate.pos == observed.pos
        && candidate.pos.can_modify_noun()
        && candidate.features.case == Some(expected.case)
        && candidate.features.number == Some(expected.number)
        && expected
            .gender
            .is_none_or(|gender| candidate.features.gender == Some(gender))
        && same_dictionary_ref_for_agreement(candidate.lemma_id.as_ref(), observed.lemma_id.as_ref())
        && same_dictionary_ref_for_agreement(candidate.paradigm_id.as_ref(), observed.paradigm_id.as_ref())
        && same_inflection_variant_tags(candidate, observed)
        && lower_ru(&candidate.form) != lower_ru(&observed.form);
    if !common {
        return false;
    }

    match observed.pos {
        crate::morph::PartOfSpeech::Adjective => {
            candidate.features.adjective_form == observed.features.adjective_form
                && candidate.features.degree == observed.features.degree
        }
        crate::morph::PartOfSpeech::Participle => {
            candidate.features.adjective_form == observed.features.adjective_form
                && same_if_known_for_agreement(candidate.features.aspect, observed.features.aspect)
                && same_if_known_for_agreement(candidate.features.tense, observed.features.tense)
                && same_if_known_for_agreement(candidate.features.voice, observed.features.voice)
                && same_if_known_for_agreement(
                    candidate.features.verb_form,
                    observed.features.verb_form,
                )
        }
        _ => false,
    }
}

fn unique_value<T>(values: impl Iterator<Item = Option<T>>) -> Option<T>
where
    T: Copy + Eq,
{
    let mut found = None;
    for value in values {
        let value = value?;
        if found.is_some_and(|existing| existing != value) {
            return None;
        }
        found = Some(value);
    }
    found
}

fn same_if_known_for_agreement<T: Eq>(left: Option<T>, right: Option<T>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left == right,
        _ => true,
    }
}

fn same_dictionary_ref_for_agreement<T: Eq>(left: Option<&T>, right: Option<&T>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left == right,
        _ => true,
    }
}

fn replace_token_inside_span(
    text: &str,
    span: Span,
    token_span: Span,
    replacement: &str,
) -> String {
    format!(
        "{}{}{}",
        &text[span.start..token_span.start],
        replacement,
        &text[token_span.end..span.end]
    )
}
