fn missing_comma_before_postpositive_participle_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let tokens = ctx.tokens();
    let ambiguity = ctx.fact_store().ambiguity();
    let mut out = Vec::new();

    for participle_index in 0..tokens.len() {
        if tokens[participle_index].kind != TokenKind::Word {
            continue;
        }
        let participles = crate::morph::prefer_project_analyses(
            ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(participle_index))
                .to_vec(),
        );
        if participles.is_empty()
            || participles.iter().any(|analysis| {
                analysis.pos != crate::morph::PartOfSpeech::Participle
                    || analysis.features.adjective_form != Some(crate::morph::AdjectiveForm::Full)
            })
        {
            continue;
        }
        // If an unambiguous adverb immediately precedes the participle, that word is
        // evidence for a pre-participle dependent inside the phrase. The basic detector
        // cannot recover the phrase's left edge and would place the comma before the
        // participle itself; leave this shape to the expanded detector instead.
        if expanded_participle_preposed_adverb_run(ctx, participle_index).is_some() {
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
            participle_index,
            &participles,
            &analyses_for_token,
        ) else {
            continue;
        };
        if !participle_head_has_compatible_reading(&participles, &head_analyses) {
            continue;
        }
        let Some(boundary_index) = previous_non_whitespace_token(tokens, participle_index) else {
            continue;
        };
        if boundary_index < head_index || tokens[boundary_index].kind != TokenKind::Word {
            continue;
        }

        let gap = Span::new(tokens[boundary_index].span.end, tokens[participle_index].span.start);
        if gap.start == gap.end
            || !ctx.text[gap.start..gap.end].chars().all(char::is_whitespace)
            || ctx.text[gap.start..gap.end].contains(['\n', '\r'])
        {
            continue;
        }
        let Some((closing_comma, main_predicate)) = proven_participle_phrase_right_boundary(
            ctx,
            participle_index,
            &head_analyses,
        ) else {
            continue;
        };
        let phrase_span = Span::new(tokens[head_index].span.start, tokens[closing_comma].span.end);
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
            &tokens[head_index],
            &tokens[participle_index],
            &tokens[main_predicate],
            gap,
        ));
        out.push(issue);
    }
    Ok(out)
}

fn participle_head_has_compatible_reading(
    participles: &[crate::morph::MorphAnalysis],
    heads: &[crate::morph::MorphAnalysis],
) -> bool {
    participles.iter().any(|participle| {
        heads.iter().any(|head| {
            crate::morph::adj_noun_agreement_check(participle, head).compatibility
                == crate::morph::MorphCompatibility::Compatible
        })
    })
}

fn proven_participle_phrase_right_boundary(
    ctx: &DetectorContext<'_>,
    participle_index: usize,
    head_analyses: &[crate::morph::MorphAnalysis],
) -> Option<(usize, usize)> {
    let tokens = ctx.tokens();
    let ambiguity = ctx.fact_store().ambiguity();
    let participles = ambiguity
        .analyses_for_token(crate::analysis::TokenIndex::new(participle_index));
    let mut words_scanned = 0usize;
    let mut dependent_words_inside = 0usize;
    let mut closing = None;
    for (index, token) in tokens.iter().enumerate().skip(participle_index + 1) {
        if token.kind == TokenKind::Punctuation {
            if token.text == "," && dependent_words_inside > 0 {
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
        words_scanned += 1;
        if words_scanned > 8 || token_proves_predicate(ctx, token) {
            return None;
        }
        if crate::syntax::is_coordination_conjunction(token.text) {
            continue;
        }
        let analyses = ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index));
        if analyses
            .iter()
            .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Participle)
        {
            if coordinated_full_participle_matches_head(tokens, ambiguity, index, head_analyses) {
                continue;
            }
            return None;
        }
        if analyses
            .iter()
            .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
            && participle_head_has_compatible_reading(participles, analyses)
        {
            return None;
        }
        dependent_words_inside += 1;
    }
    let closing = closing?;
    proven_main_predicate_after_participle_closing(ctx, closing, head_analyses)
        .map(|predicate| (closing, predicate))
}

fn proven_main_predicate_after_participle_closing(
    ctx: &DetectorContext<'_>,
    closing: usize,
    head_analyses: &[crate::morph::MorphAnalysis],
) -> Option<usize> {
    let tokens = ctx.tokens();
    let ambiguity = ctx.fact_store().ambiguity();
    let mut words_after = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(closing + 1) {
        if token.kind == TokenKind::Punctuation
            && token
                .text
                .chars()
                .any(|ch| matches!(ch, ';' | ':' | '.' | '!' | '?' | '—'))
        {
            return None;
        }
        if token.kind != TokenKind::Word {
            continue;
        }
        if crate::syntax::is_coordination_conjunction(token.text) {
            return None;
        }
        words_after += 1;
        if words_after > 8 {
            return None;
        }
        let analyses = ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index));
        if token_proves_predicate(ctx, token) {
            return head_predicate_has_compatible_reading(head_analyses, analyses)
                .then_some(index);
        }
        if let Some(predicate_index) = participle_adjacent_word_index(tokens, index)
            && token_proves_predicate(ctx, &tokens[predicate_index])
        {
            let predicate_analyses = ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(predicate_index));
            if crate::syntax::readings_prove_nominative_subject(analyses, predicate_analyses)
                && crate::morph::subject_predicate_feature_unification(analyses, predicate_analyses)
                    .compatibility()
                    == crate::morph::MorphCompatibility::Compatible
            {
                return Some(predicate_index);
            }
        }
    }
    None
}

fn previous_non_whitespace_token(tokens: &[Token<'_>], index: usize) -> Option<usize> {
    (0..index)
        .rev()
        .find(|candidate| tokens[*candidate].kind != TokenKind::Whitespace)
}

fn postpositive_participle_opening_comma_proof(
    head: &Token<'_>,
    participle: &Token<'_>,
    main_predicate: &Token<'_>,
    span: Span,
) -> crate::syntax::DiagnosticProof {
    crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::PunctuationConflict,
        crate::syntax::SyntaxConfidence::Strong,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "participle_head",
        head.text,
        Some(head.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "postpositive_participle",
        participle.text,
        Some(participle.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "main_predicate",
        main_predicate.text,
        Some(main_predicate.span),
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "postpositive_participle_opening_comma".to_owned(),
        expected: vec![",".to_owned()],
        observed: vec!["missing".to_owned()],
        span,
    })
}
