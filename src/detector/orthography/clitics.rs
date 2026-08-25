fn clitic_hyphen_missing_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    group: &str,
    message: &str,
) -> Result<Vec<Issue>> {
    let Some(group) = CliticHyphenGroup::parse(group) else {
        anyhow::bail!("unknown clitic hyphen group `{}` in rule `{}`", group, rule.id);
    };
    let mut out = Vec::new();

    for window in ctx.tokens().windows(3) {
        let [base, ws, particle] = window else { continue; };
        if base.kind != TokenKind::Word
            || ws.kind != TokenKind::Whitespace
            || ws.text.contains('\n')
            || particle.kind != TokenKind::Word
        {
            continue;
        }
        let Some(suggestion) = RussianCliticModel::suggest_missing_hyphen(base.text, particle.text, group) else {
            continue;
        };
        out.push(mk_issue(
            rule,
            ctx,
            Span::new(base.span.start, particle.span.end),
            message.to_owned(),
            Some(suggestion.replacement),
        ));
    }

    Ok(out)
}

fn negated_verb_spacing_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();

    for token in ctx.word_tokens() {
        let Some(suggestion) = split_negated_verb_candidate(token.text, ctx.morph) else {
            continue;
        };
        out.push(mk_issue(
            rule,
            ctx,
            token.span,
            message.to_owned(),
            Some(suggestion.replacement),
        ));
    }

    Ok(out)
}

fn taki_particle_hyphen_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for window in ctx.tokens().windows(3) {
        let [base, ws, particle] = window else {
            continue;
        };
        if base.kind != TokenKind::Word
            || ws.kind != TokenKind::Whitespace
            || ws.text.contains(['\n', '\r'])
            || particle.kind != TokenKind::Word
            || ctx.analysis.span_overlaps_technical(Span::new(base.span.start, particle.span.end))
        {
            continue;
        }
        let Some(replacement) = RussianCliticModel::suggest_taki_hyphen(base.text, particle.text, ctx.morph) else {
            continue;
        };
        out.push(mk_issue(
            rule,
            ctx,
            Span::new(base.span.start, particle.span.end),
            message.to_owned(),
            Some(replacement),
        ));
    }
    Ok(out)
}

fn imperative_ka_hyphen_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for window in ctx.tokens().windows(3) {
        let [base, ws, particle] = window else { continue; };
        if base.kind != TokenKind::Word
            || ws.kind != TokenKind::Whitespace
            || ws.text.contains(['\n', '\r'])
            || particle.kind != TokenKind::Word
        {
            continue;
        }
        let Some(replacement) = RussianCliticModel::suggest_imperative_ka_hyphen(
            base.text,
            particle.text,
            ctx.morph,
        ) else {
            continue;
        };
        out.push(mk_issue(
            rule,
            ctx,
            Span::new(base.span.start, particle.span.end),
            message.to_owned(),
            Some(replacement),
        ));
    }
    Ok(out)
}

fn postpositive_de_hyphen_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let tokens = ctx.tokens();
    let mut out = Vec::new();
    for (start, window) in tokens.windows(3).enumerate() {
        let [base, ws, particle] = window else { continue; };
        let span = Span::new(base.span.start, particle.span.end);
        if base.kind != TokenKind::Word
            || ws.kind != TokenKind::Whitespace
            || ws.text.contains(['\n', '\r'])
            || particle.kind != TokenKind::Word
            || ctx.analysis.span_overlaps_technical(span)
            || postpositive_de_has_proper_name_continuation(ctx, start + 2)
        {
            continue;
        }
        let Some(replacement) = RussianCliticModel::suggest_postpositive_de_hyphen(
            base.text,
            particle.text,
            ctx.morph,
        ) else {
            continue;
        };
        let mut issue = mk_issue(rule, ctx, span, message.to_owned(), Some(replacement));
        issue.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::LexicalConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_fact(crate::syntax::DiagnosticFact::new(
                "postpositive_particle",
                "де",
                Some(particle.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "host_token",
                base.text,
                Some(base.span),
            ))
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "PostpositiveDeSeparatedFromHost".to_owned(),
                expected: vec!["HyphenatedParticle".to_owned()],
                observed: vec!["SeparateParticle".to_owned()],
                span,
            }),
        );
        out.push(issue);
    }
    Ok(out)
}

fn postpositive_de_has_proper_name_continuation(
    ctx: &DetectorContext<'_>,
    particle_index: usize,
) -> bool {
    let Some(next) = ctx.tokens().iter().skip(particle_index + 1).find(|token| {
        token.kind != TokenKind::Whitespace
    }) else {
        return false;
    };
    if next.kind != TokenKind::Word {
        return false;
    }
    let uppercase = next.text.chars().next().is_some_and(char::is_uppercase);
    if uppercase {
        return true;
    }
    crate::morph::prefer_project_analyses(ctx.morph.analyze(next.text))
        .iter()
        .any(|analysis| {
            analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::ProperName)
        })
}
