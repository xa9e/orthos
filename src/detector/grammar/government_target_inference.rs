fn replacement_expected_cases(
    ctx: &DetectorContext<'_>,
    frame: &GovernmentFrame<'_>,
) -> Vec<crate::morph::Case> {
    if frame.kind == GovernmentFrameKind::Preposition
        && lower_ru(frame.governor.token.text) == "по"
        && frame.expected_cases.contains(&crate::morph::Case::Dative)
        && governed_group_starts_with_distributive_one(ctx, frame)
    {
        return vec![crate::morph::Case::Dative];
    }
    frame.expected_cases.clone()
}

fn replacement_expected_numbers(
    ctx: &DetectorContext<'_>,
    frame: &GovernmentFrame<'_>,
    expected_cases: &[crate::morph::Case],
) -> Option<Vec<crate::morph::Number>> {
    if !frame.expected_numbers.is_empty() {
        return Some(frame.expected_numbers.clone());
    }

    let intermediate = ctx
        .tokens()
        .iter()
        .enumerate()
        .filter(|(_, token)| {
            token.kind == TokenKind::Word
                && token.span.start > frame.governor.token.span.start
                && token.span.start < frame.dependent.token.span.start
                && token.span.start >= frame.dependent_group_span.unwrap_or(frame.span).start
                && token.span.end <= frame.span.end
        })
        .collect::<Vec<_>>();
    let contains_numeral = intermediate.iter().any(|(token_index, _)| {
        ctx.analysis
            .analyses_for_token_index(crate::analysis::TokenIndex::new(*token_index))
            .iter()
            .any(|analysis| analysis.pos == PartOfSpeech::Numeral)
    });
    if !contains_numeral {
        return Some(Vec::new());
    }
    if expected_cases.len() != 1 {
        return None;
    }

    let target_case = expected_cases[0];
    let numbers = intermediate
        .into_iter()
        .flat_map(|(token_index, _)| {
            ctx.analysis
                .analyses_for_token_index(crate::analysis::TokenIndex::new(token_index))
                .iter()
                .filter_map(crate::morph::numeral_government_expectation)
                .filter(move |expectation| expectation.case == target_case)
                .map(|expectation| expectation.number)
        })
        .collect::<BTreeSet<_>>();
    (numbers.len() == 1).then(|| numbers.into_iter().collect())
}

fn governed_group_starts_with_distributive_one(
    ctx: &DetectorContext<'_>,
    frame: &GovernmentFrame<'_>,
) -> bool {
    let words = word_tokens_in_span(ctx.tokens(), frame.span);
    if words.len() < 3
        || words.first().is_none_or(|token| token.span != frame.governor.token.span)
        || words.last().is_none_or(|token| token.span != frame.dependent.token.span)
    {
        return false;
    }
    let readings = ctx
        .morph
        .analyze(words[1].text)
        .into_iter()
        .filter(|analysis| {
            lower_ru(&analysis.lemma) == "один"
                && matches!(
                    analysis.pos,
                    PartOfSpeech::Adjective | PartOfSpeech::Numeral
                )
                && analysis.features.number == Some(crate::morph::Number::Singular)
        })
        .collect::<Vec<_>>();
    !readings.is_empty()
        && readings
            .iter()
            .any(|analysis| analysis.features.case == Some(crate::morph::Case::Dative))
        && readings
            .iter()
            .all(|analysis| analysis.features.case != Some(crate::morph::Case::Accusative))
}
