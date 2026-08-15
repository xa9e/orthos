fn repeated_word_detector(rule: &Rule, ctx: &DetectorContext<'_>, message: &str) -> Result<Vec<Issue>> {
    let tokens = ctx.tokens();
    let mut out = Vec::new();
    let mut prev_word: Option<&Token<'_>> = None;

    for token in tokens {
        if token.kind != TokenKind::Word {
            if !matches!(token.kind, TokenKind::Whitespace)
                || token.text.contains(['\n', '\r'])
            {
                prev_word = None;
            }
            continue;
        }

        if let Some(prev) = prev_word
            && repeated_word_surface_is_actionable(prev.text)
            && repeated_word_surface_is_actionable(token.text)
            && lower_ru(prev.text) == lower_ru(token.text)
        {
            let candidate = Span::new(prev.span.start, token.span.end);
            if ctx.analysis.span_overlaps_technical(candidate) {
                prev_word = Some(token);
                continue;
            }
            let mut issue = mk_issue(
                rule,
                ctx,
                candidate,
                message.to_owned(),
                Some(prev.text.to_owned()),
            );
            if repeated_noun_duplicate_is_proven(ctx, prev, token) {
                issue.proof = Some(
                    crate::syntax::DiagnosticProof::new(
                        crate::syntax::DiagnosticProofKind::LexicalConflict,
                        crate::syntax::SyntaxConfidence::Strong,
                    )
                    .with_fact(crate::syntax::DiagnosticFact::new(
                        "repeated_noun",
                        prev.text,
                        Some(candidate),
                    ))
                    .with_conflict(crate::syntax::DiagnosticConflict {
                        kind: "adjacent_duplicate_noun".to_owned(),
                        expected: vec![prev.text.to_owned()],
                        observed: vec![format!("{} {}", prev.text, token.text)],
                        span: candidate,
                    }),
                );
            }
            out.push(issue);
        }
        prev_word = Some(token);
    }

    Ok(out)
}

fn repeated_noun_duplicate_is_proven(
    ctx: &DetectorContext<'_>,
    left: &Token<'_>,
    right: &Token<'_>,
) -> bool {
    let left_analyses = ctx.morph.analyze(left.text);
    let right_analyses = ctx.morph.analyze(right.text);
    if left_analyses.is_empty() || right_analyses.is_empty() {
        return false;
    }
    let left_nouns = left_analyses.iter().all(|analysis| analysis.pos == PartOfSpeech::Noun);
    let right_nouns = right_analyses.iter().all(|analysis| analysis.pos == PartOfSpeech::Noun);
    let same_lemma = left_analyses.iter().all(|left_analysis| {
        right_analyses
            .iter()
            .all(|right_analysis| left_analysis.lemma == right_analysis.lemma)
    });
    left_nouns && right_nouns && same_lemma
}

fn repeated_word_surface_is_actionable(surface: &str) -> bool {
    surface
        .chars()
        .filter(|character| ('а'..='я').contains(&character.to_lowercase().next().unwrap_or(*character)) || matches!(character, 'ё' | 'Ё'))
        .take(2)
        .count()
        >= 2
}
