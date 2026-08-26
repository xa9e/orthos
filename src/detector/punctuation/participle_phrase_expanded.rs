#[derive(Debug, Copy, Clone, Default)]
struct ExpandedParticipleFeatures {
    preposed_adverbial: bool,
    coordinated_with_leading_adverb: bool,
    nested_prepositive_participle: bool,
}

impl ExpandedParticipleFeatures {
    fn any(self) -> bool {
        self.preposed_adverbial
            || self.coordinated_with_leading_adverb
            || self.nested_prepositive_participle
    }
}

#[derive(Debug, Clone)]
struct ExpandedParticiplePrefix {
    phrase_start: usize,
    head_index: usize,
    head_analyses: Vec<crate::morph::MorphAnalysis>,
    dependent_words: usize,
    features: ExpandedParticipleFeatures,
}

fn missing_comma_before_postpositive_participle_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let tokens = ctx.tokens();
    let ambiguity = ctx.fact_store().ambiguity();
    let mut out = Vec::new();

    for participle_index in 0..tokens.len() {
        let participles = expanded_full_participle_analyses(ambiguity, participle_index);
        if participles.is_empty() {
            continue;
        }
        let Some(prefix) = expanded_participle_prefix(ctx, participle_index, &participles) else {
            continue;
        };
        let Some(boundary_index) = previous_non_whitespace_token(tokens, prefix.phrase_start)
        else {
            continue;
        };
        if boundary_index < prefix.head_index || tokens[boundary_index].kind != TokenKind::Word {
            continue;
        }
        let gap = Span::new(
            tokens[boundary_index].span.end,
            tokens[prefix.phrase_start].span.start,
        );
        if !horizontal_whitespace_gap(ctx, gap) {
            continue;
        }

        let Some((closing_comma, main_predicate, features)) =
            expanded_participle_existing_closing_boundary(
                ctx,
                participle_index,
                &participles,
                &prefix.head_analyses,
                prefix.dependent_words,
                prefix.features,
            )
        else {
            continue;
        };
        if !features.any()
            || expanded_participle_crosses_clause_dependency(
                ctx,
                prefix.phrase_start,
                closing_comma,
            )
        {
            continue;
        }
        let phrase_span = Span::new(
            tokens[prefix.head_index].span.start,
            tokens[closing_comma].span.end,
        );
        if ctx.analysis.span_overlaps_technical(phrase_span)
            || ctx.analysis.span_overlaps_grammar_opaque(phrase_span)
        {
            continue;
        }

        let original_gap = &ctx.text[gap.start..gap.end];
        let mut issue = mk_issue(
            rule,
            ctx,
            gap,
            message.to_owned(),
            Some(format!(",{original_gap}")),
        );
        issue.proof = Some(postpositive_participle_opening_comma_proof(
            &tokens[prefix.head_index],
            &tokens[participle_index],
            &tokens[main_predicate],
            gap,
        ));
        out.push(issue);
    }
    Ok(out)
}

fn missing_comma_after_postpositive_participle_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let tokens = ctx.tokens();
    let ambiguity = ctx.fact_store().ambiguity();
    let mut out = Vec::new();

    for participle_index in 0..tokens.len() {
        let participles = expanded_full_participle_analyses(ambiguity, participle_index);
        if participles.is_empty() {
            continue;
        }
        let preposed = expanded_participle_preposed_adverb_run(ctx, participle_index);
        let phrase_start = preposed.map(|(start, _)| start).unwrap_or(participle_index);
        let Some(opening_comma) = previous_non_whitespace_token(tokens, phrase_start) else {
            continue;
        };
        if tokens[opening_comma].kind != TokenKind::Punctuation || tokens[opening_comma].text != ","
        {
            continue;
        }
        let analyses_for_token = |index: usize| {
            crate::morph::prefer_project_analyses(
                ambiguity
                    .analyses_for_token(crate::analysis::TokenIndex::new(index))
                    .to_vec(),
            )
        };
        let Some((head_index, head_analyses)) = crate::syntax::resolve_participle_head_before(
            tokens,
            opening_comma,
            &participles,
            &analyses_for_token,
        ) else {
            continue;
        };
        if !participle_head_has_compatible_reading(&participles, &head_analyses) {
            continue;
        }

        let mut features = ExpandedParticipleFeatures::default();
        let dependent_words = preposed.map(|(_, count)| count).unwrap_or(0);
        features.preposed_adverbial = dependent_words > 0;
        let Some((gap, main_predicate, features)) = expanded_participle_missing_closing_boundary(
            ctx,
            participle_index,
            &participles,
            &head_analyses,
            dependent_words,
            features,
        ) else {
            continue;
        };
        if !features.any()
            || expanded_participle_crosses_clause_dependency(ctx, phrase_start, main_predicate)
        {
            continue;
        }
        let phrase_span = Span::new(tokens[head_index].span.start, gap.end);
        if ctx.analysis.span_overlaps_technical(phrase_span)
            || ctx.analysis.span_overlaps_grammar_opaque(phrase_span)
        {
            continue;
        }

        let original_gap = &ctx.text[gap.start..gap.end];
        let mut issue = mk_issue(
            rule,
            ctx,
            gap,
            message.to_owned(),
            Some(format!(",{original_gap}")),
        );
        issue.proof = Some(postpositive_participle_closing_comma_proof(
            &tokens[head_index],
            &tokens[participle_index],
            &tokens[main_predicate],
            gap,
        ));
        out.push(issue);
    }
    Ok(out)
}

fn expanded_participle_prefix(
    ctx: &DetectorContext<'_>,
    participle_index: usize,
    participles: &[crate::morph::MorphAnalysis],
) -> Option<ExpandedParticiplePrefix> {
    let tokens = ctx.tokens();
    let ambiguity = ctx.fact_store().ambiguity();
    let preposed = expanded_participle_preposed_adverb_run(ctx, participle_index);
    let phrase_start = preposed.map(|(start, _)| start).unwrap_or(participle_index);
    if previous_non_whitespace_token(tokens, phrase_start).is_some_and(|index| {
        tokens[index].kind == TokenKind::Word
            && crate::syntax::is_coordination_conjunction(tokens[index].text)
    }) {
        return None;
    }
    let analyses_for_token = |index: usize| {
        crate::morph::prefer_project_analyses(
            ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(index))
                .to_vec(),
        )
    };
    let (head_index, head_analyses) = crate::syntax::resolve_participle_head_before(
        tokens,
        phrase_start,
        participles,
        &analyses_for_token,
    )?;
    if !participle_head_has_compatible_reading(participles, &head_analyses) {
        return None;
    }
    let dependent_words = preposed.map(|(_, count)| count).unwrap_or(0);
    Some(ExpandedParticiplePrefix {
        phrase_start,
        head_index,
        head_analyses,
        dependent_words,
        features: ExpandedParticipleFeatures {
            preposed_adverbial: dependent_words > 0,
            ..ExpandedParticipleFeatures::default()
        },
    })
}

fn expanded_full_participle_analyses(
    ambiguity: &crate::syntax::AmbiguityModel<'_>,
    index: usize,
) -> Vec<crate::morph::MorphAnalysis> {
    crate::syntax::project_full_participle_analyses(
        ambiguity
            .analyses_for_token(crate::analysis::TokenIndex::new(index))
            .to_vec(),
    )
}

fn expanded_participle_preposed_adverb_run(
    ctx: &DetectorContext<'_>,
    participle_index: usize,
) -> Option<(usize, usize)> {
    let tokens = ctx.tokens();
    let ambiguity = ctx.fact_store().ambiguity();
    let mut current = previous_non_whitespace_token(tokens, participle_index)?;
    if !expanded_unambiguous_adverb(ambiguity, current)
        || !horizontal_whitespace_between_tokens(ctx, current, participle_index)
    {
        return None;
    }
    let mut start = current;
    let mut count = 1usize;
    while let Some(previous) = previous_non_whitespace_token(tokens, current) {
        if !expanded_unambiguous_adverb(ambiguity, previous)
            || !horizontal_whitespace_between_tokens(ctx, previous, current)
        {
            break;
        }
        start = previous;
        current = previous;
        count += 1;
        if count >= 3 {
            break;
        }
    }
    Some((start, count))
}

fn expanded_unambiguous_adverb(
    ambiguity: &crate::syntax::AmbiguityModel<'_>,
    index: usize,
) -> bool {
    let analyses = ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index));
    !analyses.is_empty()
        && analyses
            .iter()
            .all(|analysis| analysis.pos == crate::morph::PartOfSpeech::Adverb)
}

fn horizontal_whitespace_between_tokens(
    ctx: &DetectorContext<'_>,
    left: usize,
    right: usize,
) -> bool {
    let tokens = ctx.tokens();
    if left >= right {
        return false;
    }
    horizontal_whitespace_gap(
        ctx,
        Span::new(tokens[left].span.end, tokens[right].span.start),
    )
}

fn horizontal_whitespace_gap(ctx: &DetectorContext<'_>, gap: Span) -> bool {
    gap.start < gap.end
        && !ctx.text[gap.start..gap.end].contains(['\n', '\r'])
        && ctx.text[gap.start..gap.end]
            .chars()
            .all(char::is_whitespace)
}

fn expanded_participle_existing_closing_boundary(
    ctx: &DetectorContext<'_>,
    participle_index: usize,
    participles: &[crate::morph::MorphAnalysis],
    head_analyses: &[crate::morph::MorphAnalysis],
    mut dependent_words: usize,
    mut features: ExpandedParticipleFeatures,
) -> Option<(usize, usize, ExpandedParticipleFeatures)> {
    let tokens = ctx.tokens();
    let ambiguity = ctx.fact_store().ambiguity();
    let mut words_scanned = 0usize;
    let mut closing = None;
    for (index, token) in tokens.iter().enumerate().skip(participle_index + 1) {
        if token.kind == TokenKind::Punctuation {
            if token.text == "," && dependent_words > 0 {
                closing = Some(index);
            }
            if token.text == ","
                || token
                    .text
                    .chars()
                    .any(|ch| matches!(ch, ';' | ':' | '.' | '!' | '?' | '—'))
            {
                break;
            }
        }
        if token.kind != TokenKind::Word {
            continue;
        }
        if crate::syntax::is_coordination_conjunction(token.text) {
            continue;
        }
        words_scanned += 1;
        if words_scanned > 16 || token_proves_predicate(ctx, token) {
            return None;
        }

        let full_participles = expanded_full_participle_analyses(ambiguity, index);
        if !full_participles.is_empty() {
            if let Some(had_leading_adverb) = expanded_coordinated_participle_matches_head(
                ctx,
                index,
                &full_participles,
                head_analyses,
            ) {
                features.coordinated_with_leading_adverb |= had_leading_adverb;
                continue;
            }
            if expanded_nested_prepositive_participle(ctx, index, &full_participles) {
                features.nested_prepositive_participle = true;
                dependent_words += 1;
                continue;
            }
            return None;
        }

        let analyses = ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index));
        if analyses
            .iter()
            .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
            && participle_head_has_compatible_reading(participles, analyses)
        {
            return None;
        }
        dependent_words += 1;
    }
    let closing = closing?;
    let predicate = proven_main_predicate_after_participle_closing(ctx, closing, head_analyses)?;
    Some((closing, predicate, features))
}

fn expanded_participle_missing_closing_boundary(
    ctx: &DetectorContext<'_>,
    participle_index: usize,
    participles: &[crate::morph::MorphAnalysis],
    head_analyses: &[crate::morph::MorphAnalysis],
    mut dependent_words: usize,
    mut features: ExpandedParticipleFeatures,
) -> Option<(Span, usize, ExpandedParticipleFeatures)> {
    let tokens = ctx.tokens();
    let ambiguity = ctx.fact_store().ambiguity();
    let mut words_scanned = 0usize;
    let mut previous_word = participle_index;

    for index in participle_index + 1..tokens.len() {
        let token = &tokens[index];
        if token.kind == TokenKind::Punctuation
            && (token.text == ","
                || token
                    .text
                    .chars()
                    .any(|ch| matches!(ch, ';' | ':' | '.' | '!' | '?' | '—')))
        {
            return None;
        }
        if token.kind != TokenKind::Word {
            continue;
        }
        if crate::syntax::is_coordination_conjunction(token.text) {
            continue;
        }

        let analyses = ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index));
        if dependent_words > 0
            && let Some(predicate_index) = participle_adjacent_word_index(tokens, index)
            && token_proves_predicate(ctx, &tokens[predicate_index])
        {
            let predicate_analyses =
                ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(predicate_index));
            if crate::syntax::readings_prove_nominative_subject(analyses, predicate_analyses)
                && crate::morph::subject_predicate_feature_unification(analyses, predicate_analyses)
                    .compatibility()
                    == crate::morph::MorphCompatibility::Compatible
            {
                let gap = Span::new(tokens[previous_word].span.end, token.span.start);
                if horizontal_whitespace_gap(ctx, gap) {
                    return Some((gap, predicate_index, features));
                }
            }
        }

        let full_participles = expanded_full_participle_analyses(ambiguity, index);
        if !full_participles.is_empty() {
            if let Some(had_leading_adverb) = expanded_coordinated_participle_matches_head(
                ctx,
                index,
                &full_participles,
                head_analyses,
            ) {
                features.coordinated_with_leading_adverb |= had_leading_adverb;
                words_scanned += 1;
                previous_word = index;
                continue;
            }
            if expanded_nested_prepositive_participle(ctx, index, &full_participles) {
                features.nested_prepositive_participle = true;
                dependent_words += 1;
                words_scanned += 1;
                previous_word = index;
                continue;
            }
            return None;
        }

        if token_proves_predicate(ctx, token) {
            if dependent_words == 0
                || !head_predicate_has_compatible_reading(head_analyses, analyses)
            {
                return None;
            }
            let gap = Span::new(tokens[previous_word].span.end, token.span.start);
            return horizontal_whitespace_gap(ctx, gap).then_some((gap, index, features));
        }

        if analyses
            .iter()
            .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
            && participle_head_has_compatible_reading(participles, analyses)
        {
            return None;
        }
        words_scanned += 1;
        dependent_words += 1;
        if words_scanned > 16 {
            return None;
        }
        previous_word = index;
    }
    None
}

fn expanded_coordinated_participle_matches_head(
    ctx: &DetectorContext<'_>,
    participle_index: usize,
    participles: &[crate::morph::MorphAnalysis],
    head_analyses: &[crate::morph::MorphAnalysis],
) -> Option<bool> {
    if !participle_head_has_compatible_reading(participles, head_analyses) {
        return None;
    }
    let tokens = ctx.tokens();
    let ambiguity = ctx.fact_store().ambiguity();
    let mut cursor = previous_non_whitespace_token(tokens, participle_index)?;
    let mut right = participle_index;
    if tokens[cursor].kind == TokenKind::Word
        && crate::syntax::is_coordination_conjunction(tokens[cursor].text)
        && horizontal_whitespace_between_tokens(ctx, cursor, right)
    {
        return Some(false);
    }

    let mut adverbs = 0usize;
    while tokens[cursor].kind == TokenKind::Word
        && expanded_unambiguous_adverb(ambiguity, cursor)
        && horizontal_whitespace_between_tokens(ctx, cursor, right)
        && adverbs < 2
    {
        adverbs += 1;
        right = cursor;
        cursor = previous_non_whitespace_token(tokens, cursor)?;
    }
    (adverbs > 0
        && tokens[cursor].kind == TokenKind::Word
        && crate::syntax::is_coordination_conjunction(tokens[cursor].text)
        && horizontal_whitespace_between_tokens(ctx, cursor, right))
    .then_some(true)
}

fn expanded_nested_prepositive_participle(
    ctx: &DetectorContext<'_>,
    participle_index: usize,
    participles: &[crate::morph::MorphAnalysis],
) -> bool {
    let tokens = ctx.tokens();
    let ambiguity = ctx.fact_store().ambiguity();
    let Some(next) = tokens
        .iter()
        .enumerate()
        .skip(participle_index + 1)
        .find(|(_, token)| token.kind != TokenKind::Whitespace)
        .map(|(index, _)| index)
    else {
        return false;
    };
    if tokens[next].kind != TokenKind::Word
        || !horizontal_whitespace_between_tokens(ctx, participle_index, next)
    {
        return false;
    }
    let analyses = ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(next));
    analyses
        .iter()
        .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
        && participle_head_has_compatible_reading(participles, analyses)
}

fn expanded_participle_crosses_clause_dependency(
    ctx: &DetectorContext<'_>,
    start_token: usize,
    end_token: usize,
) -> bool {
    let tokens = ctx.tokens();
    if start_token >= tokens.len() || end_token >= tokens.len() || start_token >= end_token {
        return true;
    }
    let span = Span::new(tokens[start_token].span.start, tokens[end_token].span.end);
    ctx.fact_store()
        .clause_dependency_graph()
        .links()
        .iter()
        .any(|link| span.start <= link.marker.span.start && link.marker.span.start < span.end)
}
