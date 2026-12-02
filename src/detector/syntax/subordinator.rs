
fn is_stable_predicative_multiword_subordinator(value: &str) -> bool {
    matches!(lower_ru(value).as_str(), "потому что" | "так что" | "так как" | "несмотря на то что")
}

fn stable_multiword_subordinator_comma_issue(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    marker: &crate::syntax::ClauseMarker,
    message: &str,
) -> Option<Issue> {
    let link = ctx
        .fact_store()
        .clause_dependency_graph()
        .link_for_marker_start(marker.span.start)
        .filter(|link| link.proves_subordinate_boundary())?;
    let left_predicate = &link.parent_predicate.as_ref()?.token;
    let right_predicate = &link.boundary_evidence_predicate.as_ref()?.token;

    let previous = previous_word_before_span(ctx, marker.span)?;
    // Focus/negation can require splitting the compound conjunction:
    // "не потому, что", "именно потому, что". Do not insert a comma
    // before the whole conjunction and thereby change the scope.
    if matches!(lower_ru(previous.text).as_str(), "не" | "именно" | "только" | "лишь" | "как раз") {
        return None;
    }
    let gap = &ctx.text[previous.span.end..marker.span.start];
    if gap.is_empty() || gap.contains(['\n', '\r']) || !gap.chars().all(char::is_whitespace) {
        return None;
    }

    let candidate = Span::new(previous.span.end, marker.span.start);
    let surface = &ctx.text[marker.span.start..marker.span.end];
    let mut issue = mk_issue(
        rule,
        ctx,
        candidate,
        message.to_owned(),
        Some(", ".to_owned()),
    );
    issue.proof = Some(
        crate::syntax::DiagnosticProof::new(
            crate::syntax::DiagnosticProofKind::PunctuationConflict,
            crate::syntax::SyntaxConfidence::Strong,
        )
        .with_fact(crate::syntax::DiagnosticFact::new(
            "multiword_subordinator",
            surface,
            Some(marker.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "left_predicate_core",
            left_predicate.text,
            Some(left_predicate.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "right_predicate_core",
            right_predicate.text,
            Some(right_predicate.span),
        ))
        .with_conflict(crate::syntax::DiagnosticConflict {
            kind: "missing_comma_before_predicative_multiword_subordinator".to_owned(),
            expected: vec!["comma before multiword subordinator".to_owned()],
            observed: vec!["whitespace only".to_owned()],
            span: candidate,
        }),
    );
    Some(issue)
}

fn multiword_subordinator_comma_issue(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    marker: &Token<'_>,
    message: &str,
) -> Option<Issue> {
    let particle = previous_word_before_span(ctx, marker.span)?;
    if !is_subordinator_focus_particle(particle.text) {
        return None;
    }
    let link = ctx
        .fact_store()
        .clause_dependency_graph()
        .link_for_marker_start(marker.span.start)
        .filter(|link| link.proves_subordinate_boundary())?;
    let left_predicate = &link.parent_predicate.as_ref()?.token;
    let right_predicate = &link.boundary_evidence_predicate.as_ref()?.token;
    let before_particle = previous_word_before_span(ctx, particle.span)?;
    let gap = &ctx.text[before_particle.span.end..particle.span.start];
    if gap.contains(['\n', '\r']) {
        return None;
    }
    if gap.trim().chars().next_back().is_some_and(|ch| {
        matches!(ch, ',' | ';' | ':' | '—' | '–')
    }) {
        return None;
    }
    if !gap.chars().all(char::is_whitespace) {
        return None;
    }
    let candidate = Span::new(before_particle.span.end, particle.span.start);
    let mut issue = mk_issue(
        rule,
        ctx,
        candidate,
        message.to_owned(),
        Some(", ".to_owned()),
    );
    issue.proof = Some(
        crate::syntax::DiagnosticProof::new(
            crate::syntax::DiagnosticProofKind::PunctuationConflict,
            crate::syntax::SyntaxConfidence::Strong,
        )
        .with_fact(crate::syntax::DiagnosticFact::new(
            "multiword_subordinator",
            format!("{} {}", particle.text, marker.text),
            Some(Span::new(particle.span.start, marker.span.end)),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "left_predicate_core",
            left_predicate.text,
            Some(left_predicate.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "right_predicate_core",
            right_predicate.text,
            Some(right_predicate.span),
        ))
        .with_conflict(crate::syntax::DiagnosticConflict {
            kind: "missing_comma_before_multiword_subordinator".to_owned(),
            expected: vec!["comma before focus particle".to_owned()],
            observed: vec!["no separator".to_owned()],
            span: candidate,
        }),
    );
    Some(issue)
}

fn previous_word_before_span<'a>(
    ctx: &DetectorContext<'a>,
    span: Span,
) -> Option<Token<'a>> {
    ctx.word_tokens()
        .iter()
        .take_while(|token| token.span.end <= span.start)
        .last()
        .cloned()
}

fn is_subordinator_focus_particle(value: &str) -> bool {
    matches!(lower_ru(value).as_str(), "только" | "даже" | "лишь")
}

fn next_word_after_span_is(ctx: &DetectorContext<'_>, span: Span, expected: &str) -> bool {
    ctx.word_tokens()
        .iter()
        .find(|token| token.span.start >= span.end)
        .is_some_and(|token| {
            !ctx.text[span.end..token.span.start].contains(['\n', '\r'])
                && lower_ru(token.text) == expected
        })
}
