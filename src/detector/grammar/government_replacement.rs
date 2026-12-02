fn government_frame_replacement(
    ctx: &DetectorContext<'_>,
    frame: &GovernmentFrame<'_>,
) -> Option<String> {
    if matches!(
        frame.source,
        crate::syntax::GovernmentFrameSource::NounPrepositionMismatchSeed
            | crate::syntax::GovernmentFrameSource::NounSurfaceValencySeed
            | crate::syntax::GovernmentFrameSource::NounMissingPrepositionSeed
    ) {
        return None;
    }
    let expected_cases = replacement_expected_cases(ctx, frame);
    if expected_cases.is_empty() {
        return None;
    }
    let expected_numbers = replacement_expected_numbers(ctx, frame, &expected_cases)?;
    let head_replacement =
        governed_token_replacement(ctx, frame, &expected_cases, &expected_numbers)?;
    if frame.kind == GovernmentFrameKind::Numeral && expected_cases.len() > 1 {
        // One surface must satisfy every unresolved case alternative.
        // Never turn a proven number conflict into a speculative case fix.
        let replacement_readings = crate::morph::prefer_project_analyses(
            ctx.morph.analyze(&head_replacement),
        );
        if !frame.governor.analyses.iter().all(|numeral| {
            replacement_readings.iter().any(|noun| {
                crate::morph::numeral_government_compatibility(numeral, noun)
                    == crate::morph::MorphCompatibility::Compatible
            })
        }) {
            return None;
        }
    }
    let mut replacements = vec![(frame.dependent.token.span, head_replacement)];

    // A government fix must keep the whole short nominal group grammatical.
    // If the governed head changes case, inflect every modeled pre-head
    // modifier to the same target case.  Returning `None` when a required
    // modifier form is ambiguous is preferable to suggesting a half-fixed
    // phrase such as `к новый дому`.
    let inflect_nominal_group = matches!(
        frame.kind,
        GovernmentFrameKind::Preposition
            | GovernmentFrameKind::Verb
            | GovernmentFrameKind::Adjective
            | GovernmentFrameKind::Noun
    );
    if inflect_nominal_group
        && let Some(expected_modifier) =
            expected_government_modifier_form(
                &crate::morph::prefer_project_analyses(ctx.morph.analyze(frame.dependent.token.text)),
                &expected_cases,
                &expected_numbers,
            )
    {
        for (token_index, token) in ctx.tokens().iter().enumerate() {
            if token.kind != TokenKind::Word
                || token.span.start <= frame.governor.token.span.start
                || token.span.start >= frame.dependent.token.span.start
                || token.span.start < frame.dependent_group_span.unwrap_or(frame.span).start
                || token.span.end > frame.span.end
            {
                continue;
            }
            let analyses = ctx.analysis.analyses_for_token_index(crate::analysis::TokenIndex::new(token_index));
            let modifier_readings = analyses
                .iter()
                .filter(|analysis| government_full_modifier(analysis))
                .collect::<Vec<_>>();
            if modifier_readings.is_empty() {
                continue;
            }
            if modifier_readings
                .iter()
                .any(|analysis| modifier_already_matches_target(analysis, expected_modifier))
            {
                continue;
            }

            let mut candidates = BTreeSet::new();
            for observed in modifier_readings {
                for candidate in ctx.morph.analyses_for_lemma(&observed.lemma) {
                    if analysis_matches_modifier_target(&candidate, observed, expected_modifier) {
                        candidates.insert(match_case(token.text, &candidate.form));
                    }
                }
            }
            if candidates.len() != 1 {
                return None;
            }
            replacements.push((token.span, candidates.into_iter().next()?));
        }
    } else if inflect_nominal_group && governed_span_contains_modifier_before_head(ctx, frame) {
        return None;
    }

    Some(replace_tokens_inside_span(
        ctx.text,
        frame.span,
        replacements,
    ))
}

fn expected_government_modifier_form(
    heads: &[crate::morph::MorphAnalysis],
    expected_cases: &[crate::morph::Case],
    expected_numbers: &[crate::morph::Number],
) -> Option<ExpectedModifierForm> {
    if expected_cases.len() != 1 {
        return None;
    }
    let number = if expected_numbers.is_empty() {
        unique_value(heads.iter().map(|analysis| analysis.features.number))?
    } else if expected_numbers.len() == 1 {
        expected_numbers[0]
    } else {
        return None;
    };
    let gender = match number {
        crate::morph::Number::Singular => {
            Some(unique_value(heads.iter().map(|analysis| analysis.features.gender))?)
        }
        crate::morph::Number::Plural => None,
    };
    Some(ExpectedModifierForm {
        case: expected_cases[0],
        number,
        gender,
    })
}

fn modifier_already_matches_target(
    analysis: &crate::morph::MorphAnalysis,
    expected: ExpectedModifierForm,
) -> bool {
    analysis.pos.can_modify_noun()
        && analysis.features.case == Some(expected.case)
        && analysis.features.number == Some(expected.number)
        && expected
            .gender
            .is_none_or(|gender| analysis.features.gender == Some(gender))
}

fn governed_span_contains_modifier_before_head(
    ctx: &DetectorContext<'_>,
    frame: &GovernmentFrame<'_>,
) -> bool {
    ctx.tokens().iter().enumerate().any(|(token_index, token)| {
        token.kind == TokenKind::Word
            && token.span.start > frame.governor.token.span.start
            && token.span.start < frame.dependent.token.span.start
            && token.span.start >= frame.dependent_group_span.unwrap_or(frame.span).start
            && token.span.end <= frame.span.end
            && ctx
                .analysis
                .analyses_for_token_index(crate::analysis::TokenIndex::new(token_index))
                .iter()
                .any(government_full_modifier)
    })
}

fn government_full_modifier(analysis: &crate::morph::MorphAnalysis) -> bool {
    analysis.pos.can_modify_noun()
        && analysis.features.adjective_form != Some(crate::morph::AdjectiveForm::Short)
}

fn replace_tokens_inside_span(
    text: &str,
    span: Span,
    mut replacements: Vec<(Span, String)>,
) -> String {
    replacements.sort_by_key(|(token_span, _)| token_span.start);
    let mut out = text[span.start..span.end].to_owned();
    for (token_span, replacement) in replacements.into_iter().rev() {
        let start = token_span.start - span.start;
        let end = token_span.end - span.start;
        out.replace_range(start..end, &replacement);
    }
    out
}

fn governed_token_replacement(
    ctx: &DetectorContext<'_>,
    frame: &GovernmentFrame<'_>,
    expected_cases: &[crate::morph::Case],
    expected_numbers: &[crate::morph::Number],
) -> Option<String> {
    let mut candidates = BTreeSet::new();
    let observed_readings = crate::morph::prefer_project_analyses(
        ctx.morph.analyze(frame.dependent.token.text),
    );
    for observed in &observed_readings {
        for candidate in crate::morph::prefer_project_analyses(
            ctx.morph.analyses_for_lemma(&observed.lemma),
        ) {
            if !analysis_matches_government_target(
                &candidate,
                observed,
                expected_cases,
                expected_numbers,
            ) {
                continue;
            }
            candidates.insert(match_case(frame.dependent.token.text, &candidate.form));
        }
    }

    if candidates.len() == 1 {
        candidates.into_iter().next()
    } else {
        None
    }
}

fn analysis_matches_government_target(
    candidate: &crate::morph::MorphAnalysis,
    observed: &crate::morph::MorphAnalysis,
    expected_cases: &[crate::morph::Case],
    expected_numbers: &[crate::morph::Number],
) -> bool {
    candidate.lemma == observed.lemma
        && candidate.pos == observed.pos
        && candidate
            .features
            .case
            .is_some_and(|case| expected_cases.contains(&case))
        && target_number_matches(candidate.features.number, observed.features.number, expected_numbers)
        && same_if_known(candidate.features.gender, observed.features.gender)
        && same_if_known(candidate.features.animacy, observed.features.animacy)
        && same_if_known(candidate.features.adjective_form, observed.features.adjective_form)
        && same_if_known(candidate.features.degree, observed.features.degree)
        && same_dictionary_ref(candidate.lemma_id.as_ref(), observed.lemma_id.as_ref())
        && same_dictionary_ref(candidate.paradigm_id.as_ref(), observed.paradigm_id.as_ref())
        && same_inflection_variant_tags(candidate, observed)
        && lower_ru(&candidate.form) != lower_ru(&observed.form)
}

fn target_number_matches(
    candidate: Option<crate::morph::Number>,
    observed: Option<crate::morph::Number>,
    expected_numbers: &[crate::morph::Number],
) -> bool {
    if expected_numbers.is_empty() {
        return same_if_known(candidate, observed);
    }
    candidate.is_some_and(|number| expected_numbers.contains(&number))
}

fn same_if_known<T: Eq>(left: Option<T>, right: Option<T>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left == right,
        _ => true,
    }
}

fn same_dictionary_ref<T: Eq>(left: Option<&T>, right: Option<&T>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left == right,
        _ => true,
    }
}

fn government_frame_matches_span_shape<'a>(
    frame: &GovernmentFrame<'a>,
    tokens: &[Token<'a>],
    shape: GovernmentSpanShape,
) -> bool {
    let words = word_tokens_in_span(tokens, frame.span);
    let Some(first) = words.first() else { return false; };
    let Some(last) = words.last() else { return false; };
    if last.span != frame.dependent.token.span {
        return false;
    }

    match shape {
        GovernmentSpanShape::Adjacent => {
            words.len() == 2 && first.span == frame.governor.token.span
        }
        GovernmentSpanShape::GovernedGroup => {
            words.len() > 2 && first.span == frame.governor.token.span
        }
        GovernmentSpanShape::Any => words
            .iter()
            .any(|word| word.span == frame.governor.token.span),
    }
}

fn has_nominal_analysis(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Noun
                    | crate::morph::PartOfSpeech::Pronoun
                    | crate::morph::PartOfSpeech::Adjective
                    | crate::morph::PartOfSpeech::Numeral
                    | crate::morph::PartOfSpeech::Participle
            )
        })
}
