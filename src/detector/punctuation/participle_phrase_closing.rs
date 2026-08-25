fn missing_comma_after_postpositive_participle_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let tokens = ctx.tokens();
    let mut out = Vec::new();
    for relation in ctx
        .fact_store()
        .morphosyntax()
        .relations_by_kind(crate::syntax::MorphosyntacticRelationKind::PostpositiveParticipleAgreement)
    {
        if !relation.is_actionable()
            || relation.constraint.compatibility() != crate::morph::MorphCompatibility::Compatible
        {
            continue;
        }
        let participle = &relation.governor;
        let head = &relation.dependent;
        if participle.role != crate::syntax::MorphosyntacticRole::Modifier
            || head.role != crate::syntax::MorphosyntacticRole::Head
        {
            continue;
        }
        let opening_gap = Span::new(head.token.span.end, participle.token.span.start);
        let opening = &ctx.text[opening_gap.start..opening_gap.end];
        if !opening.contains(',')
            || opening.contains(['\n', '\r'])
            || opening.chars().any(|ch| matches!(ch, ';' | ':' | '—' | '.'))
        {
            continue;
        }
        let Some((gap, main_predicate)) = proven_participle_closing_gap(ctx, participle.token_index.get(), &head.analyses) else {
            continue;
        };
        let phrase_span = Span::new(head.token.span.start, gap.end);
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
            &head.token,
            &participle.token,
            &tokens[main_predicate],
            gap,
        ));
        out.push(issue);
    }
    Ok(out)
}

fn proven_participle_closing_gap(
    ctx: &DetectorContext<'_>,
    participle_index: usize,
    head_analyses: &[crate::morph::MorphAnalysis],
) -> Option<(Span, usize)> {
    let tokens = ctx.tokens();
    let ambiguity = ctx.fact_store().ambiguity();
    let mut words_scanned = 0usize;
    let mut dependent_words_inside = 0usize;
    let mut previous_word = participle_index;
    for index in participle_index + 1..tokens.len() {
        let token = &tokens[index];
        if token.kind == TokenKind::Punctuation {
            if token.text == "," {
                return None;
            }
            if token.text.chars().any(|ch| matches!(ch, ';' | ':' | '.' | '!' | '?' | '—')) {
                return None;
            }
        }
        if token.kind != TokenKind::Word {
            continue;
        }
        if crate::syntax::is_coordination_conjunction(token.text) {
            continue;
        }
        let analyses = ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index));
        if dependent_words_inside > 0
            && let Some(predicate_index) = participle_adjacent_word_index(tokens, index)
            && token_proves_predicate(ctx, &tokens[predicate_index])
        {
            let predicate_analyses = ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(predicate_index));
            if crate::syntax::readings_prove_nominative_subject(analyses, predicate_analyses)
                && crate::morph::subject_predicate_feature_unification(analyses, predicate_analyses)
                    .compatibility()
                    == crate::morph::MorphCompatibility::Compatible
            {
                let gap = Span::new(tokens[previous_word].span.end, token.span.start);
                let text = &ctx.text[gap.start..gap.end];
                if !text.contains(['\n', '\r']) && text.chars().all(char::is_whitespace) {
                    return Some((gap, predicate_index));
                }
            }
        }
        if analyses
            .iter()
            .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Participle)
        {
            if coordinated_full_participle_matches_head(
                tokens,
                ambiguity,
                index,
                head_analyses,
            ) {
                words_scanned += 1;
                previous_word = index;
                continue;
            }
            return None;
        }
        if token_proves_predicate(ctx, token) {
            if dependent_words_inside == 0
                || !head_predicate_has_compatible_reading(head_analyses, analyses)
            {
                return None;
            }
            let gap = Span::new(tokens[previous_word].span.end, token.span.start);
            let text = &ctx.text[gap.start..gap.end];
            return (!text.contains(['\n', '\r']) && text.chars().all(char::is_whitespace))
                .then_some((gap, index));
        }
        words_scanned += 1;
        dependent_words_inside += 1;
        if words_scanned > 8 {
            return None;
        }
        previous_word = index;
    }
    None
}

fn coordinated_full_participle_matches_head(
    tokens: &[Token<'_>],
    ambiguity: &crate::syntax::AmbiguityModel<'_>,
    participle_index: usize,
    head_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    let Some(connector_index) = (0..participle_index)
        .rev()
        .find(|index| tokens[*index].kind != TokenKind::Whitespace)
    else {
        return false;
    };
    if tokens[connector_index].kind != TokenKind::Word
        || !crate::syntax::is_coordination_conjunction(tokens[connector_index].text)
    {
        return false;
    }
    let participles = crate::syntax::project_full_participle_analyses(
        ambiguity
            .analyses_for_token(crate::analysis::TokenIndex::new(participle_index))
            .to_vec(),
    );
    !participles.is_empty() && participle_head_has_compatible_reading(&participles, head_analyses)
}

fn participle_adjacent_word_index(tokens: &[Token<'_>], from: usize) -> Option<usize> {
    tokens
        .iter()
        .enumerate()
        .skip(from + 1)
        .find(|(_, token)| token.kind != TokenKind::Whitespace)
        .filter(|(_, token)| token.kind == TokenKind::Word)
        .map(|(index, _)| index)
}

fn head_predicate_has_compatible_reading(
    heads: &[crate::morph::MorphAnalysis],
    predicates: &[crate::morph::MorphAnalysis],
) -> bool {
    heads.iter().any(|head| {
        predicates.iter().any(|predicate| {
            crate::morph::subject_predicate_agreement_check(head, predicate).compatibility
                == crate::morph::MorphCompatibility::Compatible
        })
    })
}

fn postpositive_participle_closing_comma_proof(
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
        kind: "postpositive_participle_closing_comma".to_owned(),
        expected: vec![",".to_owned()],
        observed: vec!["missing".to_owned()],
        span,
    })
}
