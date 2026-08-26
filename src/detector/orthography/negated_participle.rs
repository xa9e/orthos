fn negated_participle_dependent_word_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let tokens = ctx.tokens();
    let mut out = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::Word || ctx.analysis.span_overlaps_technical(token.span) {
            continue;
        }
        let Some((base, participles)) = fused_ne_full_participle(token.text, ctx.morph) else {
            continue;
        };
        let Some((dependent_span, dependent_kind, head_index)) =
            proven_participle_dependency_and_head(tokens, index, ctx.morph, &participles)
        else {
            continue;
        };
        let evidence_span = Span::new(token.span.start, tokens[head_index].span.end);
        if ctx.analysis.span_overlaps_grammar_opaque(evidence_span) {
            continue;
        }
        let replacement = match_case(token.text, &format!("не {base}"));
        let mut issue = mk_issue(rule, ctx, token.span, message.to_owned(), Some(replacement));
        issue.proof = Some(negated_participle_dependency_proof(
            token,
            &tokens[head_index],
            dependent_span,
            dependent_kind,
        ));
        out.push(issue);
    }
    Ok(out)
}

fn negated_participle_preposed_dependency_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let tokens = ctx.tokens();
    let mut out = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::Word || ctx.analysis.span_overlaps_technical(token.span) {
            continue;
        }
        let Some((base, participles)) = fused_ne_full_participle(token.text, ctx.morph) else {
            continue;
        };
        if proven_participle_dependency_and_head(tokens, index, ctx.morph, &participles).is_some() {
            continue;
        }
        let Some(head_index) = next_plain_word_for_negated_participle(tokens, index) else {
            continue;
        };
        if !participle_agrees_with_proven_noun(tokens[head_index].text, ctx.morph, &participles) {
            continue;
        }
        let Some((dependent_span, dependent_kind)) =
            proven_preposed_participle_dependency(tokens, index, ctx.morph)
        else {
            continue;
        };
        let evidence_span = Span::new(dependent_span.start, tokens[head_index].span.end);
        if ctx.analysis.span_overlaps_technical(evidence_span)
            || ctx.analysis.span_overlaps_grammar_opaque(evidence_span)
        {
            continue;
        }
        let replacement = match_case(token.text, &format!("не {base}"));
        let mut issue = mk_issue(rule, ctx, token.span, message.to_owned(), Some(replacement));
        issue.proof = Some(negated_participle_dependency_proof(
            token,
            &tokens[head_index],
            dependent_span,
            dependent_kind,
        ));
        out.push(issue);
    }
    Ok(out)
}

fn proven_preposed_participle_dependency(
    tokens: &[Token<'_>],
    participle_index: usize,
    morph: &dyn MorphAnalyzer,
) -> Option<(Span, &'static str)> {
    let nearest = previous_plain_word_for_negated_participle(tokens, participle_index)?;
    let nearest_analyses =
        crate::morph::prefer_project_analyses(morph.analyze(tokens[nearest].text));
    if analyses_prove_instrumental_nominal(&nearest_analyses) {
        return Some((tokens[nearest].span, "preposed_instrumental_agent"));
    }

    let preposition = previous_plain_word_for_negated_participle(tokens, nearest)?;
    let preposition_analyses =
        crate::morph::prefer_project_analyses(morph.analyze(tokens[preposition].text));
    if !analyses_support_preposition(&preposition_analyses)
        || !crate::syntax::syntax_preposition_government_is_compatible(
            tokens[preposition].text,
            &nearest_analyses,
        )
    {
        return None;
    }
    Some((
        Span::new(tokens[preposition].span.start, tokens[nearest].span.end),
        "preposed_prepositional",
    ))
}

fn previous_plain_word_for_negated_participle(tokens: &[Token<'_>], from: usize) -> Option<usize> {
    for index in (0..from).rev() {
        let token = &tokens[index];
        match token.kind {
            TokenKind::Whitespace if token.text.contains(['\n', '\r']) => return None,
            TokenKind::Whitespace => continue,
            TokenKind::Word => return Some(index),
            _ => return None,
        }
    }
    None
}

fn fused_ne_full_participle(
    surface: &str,
    morph: &dyn MorphAnalyzer,
) -> Option<(String, Vec<crate::morph::MorphAnalysis>)> {
    let normalized = lower_ru(surface);
    let base = normalized.strip_prefix("не")?;
    if base.chars().count() < 4 {
        return None;
    }
    let analyses = crate::morph::prefer_project_analyses(morph.analyze(base));
    if analyses.is_empty()
        || analyses.iter().any(|analysis| {
            analysis.pos != crate::morph::PartOfSpeech::Participle
                || analysis.features.adjective_form != Some(crate::morph::AdjectiveForm::Full)
        })
    {
        return None;
    }
    Some((base.to_owned(), analyses))
}

fn proven_participle_dependency_and_head(
    tokens: &[Token<'_>],
    participle_index: usize,
    morph: &dyn MorphAnalyzer,
    participles: &[crate::morph::MorphAnalysis],
) -> Option<(Span, &'static str, usize)> {
    let first = next_plain_word_for_negated_participle(tokens, participle_index)?;
    let first_analyses = crate::morph::prefer_project_analyses(morph.analyze(tokens[first].text));

    if analyses_support_preposition(&first_analyses) {
        let object = next_plain_word_for_negated_participle(tokens, first)?;
        let object_analyses = crate::morph::prefer_project_analyses(morph.analyze(tokens[object].text));
        if !crate::syntax::syntax_preposition_government_is_compatible(
            tokens[first].text,
            &object_analyses,
        ) {
            return None;
        }
        let head = next_plain_word_for_negated_participle(tokens, object)?;
        return participle_agrees_with_proven_noun(tokens[head].text, morph, participles)
            .then_some((Span::new(tokens[first].span.start, tokens[object].span.end), "prepositional", head));
    }

    if analyses_prove_instrumental_nominal(&first_analyses) {
        let head = next_plain_word_for_negated_participle(tokens, first)?;
        return participle_agrees_with_proven_noun(tokens[head].text, morph, participles)
            .then_some((tokens[first].span, "instrumental_agent", head));
    }
    None
}

fn next_plain_word_for_negated_participle(tokens: &[Token<'_>], from: usize) -> Option<usize> {
    for (index, token) in tokens.iter().enumerate().skip(from + 1) {
        match token.kind {
            TokenKind::Whitespace if token.text.contains(['\n', '\r']) => return None,
            TokenKind::Whitespace => continue,
            TokenKind::Word => return Some(index),
            _ => return None,
        }
    }
    None
}

fn analyses_support_preposition(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    analyses
        .iter()
        .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Preposition)
}

fn analyses_prove_instrumental_nominal(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            matches!(analysis.pos, crate::morph::PartOfSpeech::Noun | crate::morph::PartOfSpeech::Pronoun)
                && analysis.features.case == Some(crate::morph::Case::Instrumental)
        })
}

fn participle_agrees_with_proven_noun(
    surface: &str,
    morph: &dyn MorphAnalyzer,
    participles: &[crate::morph::MorphAnalysis],
) -> bool {
    let heads = crate::morph::prefer_project_analyses(morph.analyze(surface));
    !heads.is_empty()
        && heads.iter().all(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
        && participles.iter().any(|participle| {
            heads.iter().any(|head| {
                crate::morph::adj_noun_agreement_check(participle, head).compatibility
                    == crate::morph::MorphCompatibility::Compatible
            })
        })
}

fn negated_participle_dependency_proof(
    participle: &Token<'_>,
    head: &Token<'_>,
    dependent_span: Span,
    dependent_kind: &str,
) -> crate::syntax::DiagnosticProof {
    crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::LexicalConflict,
        crate::syntax::SyntaxConfidence::Strong,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "fused_negated_participle",
        participle.text,
        Some(participle.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "dependent_kind",
        dependent_kind,
        Some(dependent_span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "participle_head",
        head.text,
        Some(head.span),
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "negated_participle_dependent_word".to_owned(),
        expected: vec!["separate_ne".to_owned()],
        observed: vec!["fused_ne".to_owned()],
        span: participle.span,
    })
}
