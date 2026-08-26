fn ne_opposition_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    oppositions: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let pairs = parse_ne_opposition_pairs(oppositions);
    let tokens = ctx.tokens();
    let mut out = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::Word {
            continue;
        }
        let normalized = lower_ru(token.text);
        let Some(base) = normalized.strip_prefix("не") else {
            continue;
        };
        if base.chars().count() < 3 {
            continue;
        }
        let Some((comma, marker, right)) = opposition_tail(tokens, index) else {
            continue;
        };
        if lower_ru(tokens[marker].text) != "а" {
            continue;
        }
        let span = Span::new(token.span.start, tokens[right].span.end);
        if ctx.analysis.span_overlaps_technical(span) || ctx.analysis.span_overlaps_grammar_opaque(span) {
            continue;
        }
        let left_analyses = crate::morph::prefer_project_analyses(ctx.morph.analyze(base));
        let right_analyses = crate::morph::prefer_project_analyses(ctx.morph.analyze(tokens[right].text));
        let Some((left_lemma, right_lemma, pos)) = proven_opposition_pair(&left_analyses, &right_analyses, &pairs) else {
            continue;
        };
        let replacement = match_case(token.text, &format!("не {base}"));
        let mut issue = mk_issue(rule, ctx, token.span, message.to_owned(), Some(replacement));
        issue.proof = Some(ne_opposition_proof(
            token,
            &tokens[comma],
            &tokens[marker],
            &tokens[right],
            &left_lemma,
            &right_lemma,
            pos,
        ));
        out.push(issue);
    }
    Ok(out)
}

fn ne_participle_opposition_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    oppositions: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let pairs = parse_ne_opposition_pairs(oppositions);
    let tokens = ctx.tokens();
    let mut out = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::Word || ctx.analysis.span_overlaps_technical(token.span) {
            continue;
        }
        let Some((base, left_participles)) = fused_ne_full_participle(token.text, ctx.morph) else {
            continue;
        };
        let Some((comma, marker, right)) = opposition_tail(tokens, index) else {
            continue;
        };
        if lower_ru(tokens[marker].text) != "а" {
            continue;
        }
        let Some(head) = next_ne_opposition_token(tokens, right) else {
            continue;
        };
        if tokens[head].kind != TokenKind::Word {
            continue;
        }
        let right_participles =
            crate::morph::prefer_project_analyses(ctx.morph.analyze(tokens[right].text));
        if !analyses_prove_full_participle(&right_participles) {
            continue;
        }
        let Some((left_lemma, right_lemma)) =
            proven_participle_opposition_pair(&left_participles, &right_participles, &pairs)
        else {
            continue;
        };
        if !participle_agrees_with_proven_noun(tokens[head].text, ctx.morph, &left_participles)
            || !participle_agrees_with_proven_noun(tokens[head].text, ctx.morph, &right_participles)
        {
            continue;
        }
        let span = Span::new(token.span.start, tokens[head].span.end);
        if ctx.analysis.span_overlaps_technical(span)
            || ctx.analysis.span_overlaps_grammar_opaque(span)
        {
            continue;
        }
        let replacement = match_case(token.text, &format!("не {base}"));
        let mut issue = mk_issue(rule, ctx, token.span, message.to_owned(), Some(replacement));
        issue.proof = Some(ne_participle_opposition_proof(
            token,
            &tokens[comma],
            &tokens[marker],
            &tokens[right],
            &tokens[head],
            &left_lemma,
            &right_lemma,
        ));
        out.push(issue);
    }
    Ok(out)
}

fn analyses_prove_full_participle(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Participle
                && analysis.features.adjective_form == Some(crate::morph::AdjectiveForm::Full)
        })
}

fn proven_participle_opposition_pair(
    left: &[crate::morph::MorphAnalysis],
    right: &[crate::morph::MorphAnalysis],
    pairs: &std::collections::BTreeSet<(String, String)>,
) -> Option<(String, String)> {
    let mut candidates = std::collections::BTreeSet::new();
    for left_analysis in left.iter().filter(|analysis| {
        analysis.pos == crate::morph::PartOfSpeech::Participle
            && analysis.features.adjective_form == Some(crate::morph::AdjectiveForm::Full)
    }) {
        for right_analysis in right.iter().filter(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Participle
                && analysis.features.adjective_form == Some(crate::morph::AdjectiveForm::Full)
        }) {
            let pair = (
                lower_ru(&left_analysis.lemma),
                lower_ru(&right_analysis.lemma),
            );
            if pairs.contains(&pair) {
                candidates.insert(pair);
            }
        }
    }
    (candidates.len() == 1).then(|| candidates.into_iter().next().unwrap())
}

fn ne_participle_opposition_proof(
    left: &Token<'_>,
    comma: &Token<'_>,
    marker: &Token<'_>,
    right: &Token<'_>,
    head: &Token<'_>,
    left_lemma: &str,
    right_lemma: &str,
) -> crate::syntax::DiagnosticProof {
    crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::LexicalConflict,
        crate::syntax::SyntaxConfidence::Strong,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "negated_participle_lemma",
        left_lemma,
        Some(left.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "opposition_marker",
        format!("{}{}", comma.text, marker.text),
        Some(Span::new(comma.span.start, marker.span.end)),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "opposed_participle_lemma",
        right_lemma,
        Some(right.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "participle_head",
        head.text,
        Some(head.span),
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "ne_participle_opposition_with_a".to_owned(),
        expected: vec!["separate_ne".to_owned()],
        observed: vec!["fused_ne".to_owned()],
        span: left.span,
    })
}

fn parse_ne_opposition_pairs(values: &[String]) -> std::collections::BTreeSet<(String, String)> {
    values
        .iter()
        .filter_map(|value| value.split_once("=>"))
        .flat_map(|(left, right)| {
            let left = lower_ru(left.trim());
            let right = lower_ru(right.trim());
            [(left.clone(), right.clone()), (right, left)]
        })
        .collect()
}

fn opposition_tail(tokens: &[Token<'_>], left: usize) -> Option<(usize, usize, usize)> {
    let comma = next_ne_opposition_token(tokens, left)?;
    if tokens[comma].kind != TokenKind::Punctuation || tokens[comma].text != "," {
        return None;
    }
    let marker = next_ne_opposition_token(tokens, comma)?;
    if tokens[marker].kind != TokenKind::Word {
        return None;
    }
    let right = next_ne_opposition_token(tokens, marker)?;
    (tokens[right].kind == TokenKind::Word).then_some((comma, marker, right))
}

fn next_ne_opposition_token(tokens: &[Token<'_>], from: usize) -> Option<usize> {
    for (index, token) in tokens.iter().enumerate().skip(from + 1) {
        if token.kind == TokenKind::Whitespace {
            if token.text.contains(['\n', '\r']) {
                return None;
            }
            continue;
        }
        return Some(index);
    }
    None
}

fn proven_opposition_pair(
    left: &[crate::morph::MorphAnalysis],
    right: &[crate::morph::MorphAnalysis],
    pairs: &std::collections::BTreeSet<(String, String)>,
) -> Option<(String, String, crate::morph::PartOfSpeech)> {
    let mut candidates = std::collections::BTreeSet::new();
    for left_analysis in left.iter().filter(|analysis| ne_opposition_pos(analysis.pos)) {
        for right_analysis in right.iter().filter(|analysis| analysis.pos == left_analysis.pos) {
            let pair = (lower_ru(&left_analysis.lemma), lower_ru(&right_analysis.lemma));
            if pairs.contains(&pair) {
                candidates.insert((pair.0, pair.1, left_analysis.pos));
            }
        }
    }
    (candidates.len() == 1).then(|| candidates.into_iter().next().unwrap())
}

fn ne_opposition_pos(pos: crate::morph::PartOfSpeech) -> bool {
    matches!(
        pos,
        crate::morph::PartOfSpeech::Noun
            | crate::morph::PartOfSpeech::Adjective
            | crate::morph::PartOfSpeech::Adverb
    )
}

fn ne_opposition_proof(
    left: &Token<'_>,
    comma: &Token<'_>,
    marker: &Token<'_>,
    right: &Token<'_>,
    left_lemma: &str,
    right_lemma: &str,
    pos: crate::morph::PartOfSpeech,
) -> crate::syntax::DiagnosticProof {
    crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::LexicalConflict,
        crate::syntax::SyntaxConfidence::Strong,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "negated_lemma",
        left_lemma,
        Some(left.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "opposition_marker",
        format!("{}{}", comma.text, marker.text),
        Some(Span::new(comma.span.start, marker.span.end)),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "opposed_lemma",
        right_lemma,
        Some(right.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "shared_part_of_speech",
        format!("{pos:?}"),
        None,
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "ne_opposition_with_a".to_owned(),
        expected: vec!["separate_ne".to_owned()],
        observed: vec!["fused_ne".to_owned()],
        span: left.span,
    })
}
