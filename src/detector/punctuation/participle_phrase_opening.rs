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

        let Some(head_index) = previous_non_whitespace_token(tokens, participle_index) else {
            continue;
        };
        if tokens[head_index].kind != TokenKind::Word {
            continue;
        }
        let head_analyses = crate::morph::prefer_project_analyses(
            ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(head_index))
                .to_vec(),
        );
        if head_analyses.is_empty()
            || head_analyses
                .iter()
                .any(|analysis| analysis.pos != crate::morph::PartOfSpeech::Noun)
            || !participle_head_has_compatible_reading(&participles, &head_analyses)
        {
            continue;
        }

        let gap = Span::new(tokens[head_index].span.end, tokens[participle_index].span.start);
        if gap.start == gap.end
            || !ctx.text[gap.start..gap.end].chars().all(char::is_whitespace)
            || ctx.text[gap.start..gap.end].contains(['\n', '\r'])
        {
            continue;
        }
        let Some((closing_comma, main_predicate)) = proven_participle_phrase_right_boundary(
            ctx,
            participle_index,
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
) -> Option<(usize, usize)> {
    let tokens = ctx.tokens();
    let ambiguity = ctx.fact_store().ambiguity();
    let mut words_inside = 0usize;
    let mut closing = None;
    for (index, token) in tokens.iter().enumerate().skip(participle_index + 1) {
        if token.kind == TokenKind::Punctuation {
            if token.text == "," && words_inside > 0 {
                closing = Some(index);
            }
            if token.text == "," || token.text.chars().any(|ch| matches!(ch, ';' | ':' | '.' | '!' | '?' | '—')) {
                break;
            }
        }
        if token.kind != TokenKind::Word {
            continue;
        }
        words_inside += 1;
        if words_inside > 8 || token_proves_predicate(ctx, token) {
            return None;
        }
        let analyses = ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index));
        if analyses.iter().any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun) {
            let participles = ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(participle_index));
            if participle_head_has_compatible_reading(participles, analyses) {
                return None;
            }
        }
    }
    let closing = closing?;
    let mut words_after = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(closing + 1) {
        if token.kind == TokenKind::Punctuation
            && token.text.chars().any(|ch| matches!(ch, ';' | ':' | '.' | '!' | '?' | '—'))
        {
            return None;
        }
        if token.kind != TokenKind::Word {
            continue;
        }
        words_after += 1;
        if words_after > 8 {
            return None;
        }
        if token_proves_predicate(ctx, token) {
            return Some((closing, index));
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
