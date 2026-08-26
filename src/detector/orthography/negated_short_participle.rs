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

fn negated_short_participle_expanded_detector(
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
        // The seed owns unknown fused forms; this branch is strictly complementary.
        if fused_ne_short_passive_participle(token.text, ctx.morph).is_some() {
            continue;
        }
        let normalized = lower_ru(token.text);
        let Some(base) = normalized.strip_prefix("не") else {
            continue;
        };
        if base.chars().count() < 3 || !proven_short_passive_participle(base, ctx.morph) {
            continue;
        }
        let fused = crate::morph::prefer_project_analyses(ctx.morph.analyze(&normalized));
        if !analyses_prove_short_passive_participle(&fused) {
            continue;
        }
        let replacement = match_case(token.text, &format!("не {base}"));
        let mut issue = mk_issue(rule, ctx, token.span, message.to_owned(), Some(replacement));
        issue.proof = Some(short_participle_ne_proof(token, base));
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
    analyses_prove_short_passive_participle(&analyses)
}

fn analyses_prove_short_passive_participle(analyses: &[crate::morph::MorphAnalysis]) -> bool {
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
