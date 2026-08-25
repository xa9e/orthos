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

fn negated_short_participle_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for token in ctx.word_tokens() {
        if ctx.analysis.span_overlaps_technical(token.span)
            || ctx.analysis.span_overlaps_grammar_opaque(token.span)
        {
            continue;
        }
        let Some(base) = fused_ne_short_passive_participle(token.text, ctx.morph) else {
            continue;
        };
        let replacement = match_case(token.text, &format!("не {base}"));
        let mut issue = mk_issue(rule, ctx, token.span, message.to_owned(), Some(replacement));
        issue.proof = Some(short_participle_ne_proof(token, &base));
        out.push(issue);
    }
    Ok(out)
}

fn short_participle_single_n_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for token in ctx.word_tokens() {
        if ctx.analysis.span_overlaps_technical(token.span)
            || ctx.analysis.span_overlaps_grammar_opaque(token.span)
        {
            continue;
        }
        let Some(candidate) = short_passive_participle_single_n_candidate(token.text, ctx.morph)
        else {
            continue;
        };
        let replacement = match_case(token.text, &candidate);
        let mut issue = mk_issue(rule, ctx, token.span, message.to_owned(), Some(replacement));
        issue.proof = Some(short_participle_single_n_proof(token, &candidate));
        out.push(issue);
    }
    Ok(out)
}

fn fused_ne_short_passive_participle(
    surface: &str,
    morph: &dyn MorphAnalyzer,
) -> Option<String> {
    let normalized = lower_ru(surface);
    let base = normalized.strip_prefix("не")?;
    if base.chars().count() < 3 || !morph.analyze(&normalized).is_empty() {
        return None;
    }
    proven_short_passive_participle(base, morph).then(|| base.to_owned())
}

fn short_passive_participle_single_n_candidate(
    surface: &str,
    morph: &dyn MorphAnalyzer,
) -> Option<String> {
    let normalized = lower_ru(surface);
    if !morph.analyze(&normalized).is_empty() {
        return None;
    }
    let chars = normalized.chars().collect::<Vec<_>>();
    let mut candidates = BTreeSet::new();
    for index in 0..chars.len().saturating_sub(1) {
        if chars[index] != 'н' || chars[index + 1] != 'н' {
            continue;
        }
        let candidate = chars
            .iter()
            .enumerate()
            .filter_map(|(candidate_index, ch)| (candidate_index != index).then_some(*ch))
            .collect::<String>();
        if proven_short_passive_participle(&candidate, morph) {
            candidates.insert(candidate);
        }
    }
    if candidates.len() != 1 {
        return None;
    }
    candidates.into_iter().next()
}

fn proven_short_passive_participle(surface: &str, morph: &dyn MorphAnalyzer) -> bool {
    let analyses = crate::morph::prefer_project_analyses(morph.analyze(surface));
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Participle
                && analysis.features.adjective_form == Some(crate::morph::AdjectiveForm::Short)
                && analysis.features.voice != Some(crate::morph::Voice::Active)
        })
        && analyses
            .iter()
            .any(|analysis| analysis.features.voice == Some(crate::morph::Voice::Passive))
}

fn short_participle_ne_proof(
    token: &Token<'_>,
    base: &str,
) -> crate::syntax::DiagnosticProof {
    crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::LexicalConflict,
        crate::syntax::SyntaxConfidence::Strong,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "short_passive_participle_base",
        base,
        Some(token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "adjective_form",
        "short",
        Some(token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "voice",
        "passive",
        Some(token.span),
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "negated_short_participle".to_owned(),
        expected: vec!["separate_ne".to_owned()],
        observed: vec!["fused_ne".to_owned()],
        span: token.span,
    })
}

fn short_participle_single_n_proof(
    token: &Token<'_>,
    candidate: &str,
) -> crate::syntax::DiagnosticProof {
    crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::LexicalConflict,
        crate::syntax::SyntaxConfidence::Strong,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "short_passive_participle_candidate",
        candidate,
        Some(token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "adjective_form",
        "short",
        Some(token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "voice",
        "passive",
        Some(token.span),
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "short_participle_single_n".to_owned(),
        expected: vec!["single_n".to_owned()],
        observed: vec!["double_n".to_owned()],
        span: token.span,
    })
}
