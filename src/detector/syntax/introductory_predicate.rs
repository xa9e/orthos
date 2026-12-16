fn introductory_candidate_is_nominal_predicate(
    ctx: &DetectorContext<'_>,
    slot: &crate::syntax::PunctuationSlot<'_>,
) -> bool {
    if !matches!(lower_ru(slot.left_token.text).as_str(), "возможно" | "вероятно") {
        return false;
    }
    let left = crate::morph::prefer_project_analyses(ctx.morph.analyze(slot.left_token.text));
    if !left.iter().any(|analysis| {
        analysis.pos == crate::morph::PartOfSpeech::Adjective
            && analysis.features.adjective_form == Some(crate::morph::AdjectiveForm::Short)
            && analysis.features.number == Some(crate::morph::Number::Singular)
            && analysis.features.gender == Some(crate::morph::Gender::Neuter)
    }) {
        return false;
    }
    let Some(head_index) = introductory_predicate_nominal_head(ctx, slot) else {
        return false;
    };
    !sentence_has_predicate_after_token(ctx, head_index)
}

fn introductory_predicate_nominal_head(
    ctx: &DetectorContext<'_>,
    slot: &crate::syntax::PunctuationSlot<'_>,
) -> Option<usize> {
    let right_index = slot.right_token_index.get();
    if token_proves_neuter_nominative_nominal(ctx, &slot.right_token) {
        return Some(right_index);
    }
    ctx.fact_store()
        .nominal_groups()
        .iter()
        .filter(|group| group.start_token() == right_index && group.is_actionable())
        .find_map(|group| {
            token_proves_neuter_nominative_nominal(ctx, &group.head.token)
                .then_some(group.head.token_index.get())
        })
}

fn token_proves_neuter_nominative_nominal(
    ctx: &DetectorContext<'_>,
    token: &Token<'_>,
) -> bool {
    let analyses = crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned());
    let nouns = analyses
        .iter()
        .filter(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
        .collect::<Vec<_>>();
    !nouns.is_empty()
        && nouns.iter().all(|analysis| {
            analysis.features.number == Some(crate::morph::Number::Singular)
                && analysis.features.gender == Some(crate::morph::Gender::Neuter)
                && matches!(
                    analysis.features.case,
                    Some(crate::morph::Case::Nominative | crate::morph::Case::Accusative)
                )
        })
        && nouns
            .iter()
            .any(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative))
}

fn sentence_has_predicate_after_token(ctx: &DetectorContext<'_>, from: usize) -> bool {
    for token in ctx.tokens().iter().skip(from + 1) {
        if token.kind == TokenKind::Punctuation
            && token.text.chars().any(|ch| matches!(ch, '.' | '!' | '?' | ';' | ':'))
        {
            break;
        }
        if token.kind != TokenKind::Word || ctx.analysis.span_overlaps_technical(token.span) {
            continue;
        }
        let analyses = crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned());
        if analyses.iter().any(analysis_is_explicit_predicate) {
            return true;
        }
    }
    false
}

fn analysis_is_explicit_predicate(analysis: &crate::morph::MorphAnalysis) -> bool {
    analysis.supports_subject_predicate_agreement()
}
