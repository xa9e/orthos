fn conjunction_junction_comma_graph_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();

    for junction in ctx
        .fact_store()
        .clause_dependency_graph()
        .junctions()
        .iter()
        .filter(|junction| junction.requires_opening_comma())
    {
        let candidate = Span::new(
            junction.outer_marker.span.end,
            junction.inner_marker.span.start,
        );
        if candidate.start >= candidate.end
            || ctx.text[candidate.start..candidate.end].contains(['\n', '\r'])
            || !ctx.text[candidate.start..candidate.end]
                .chars()
                .all(char::is_whitespace)
            || ctx.analysis.span_overlaps_grammar_opaque(candidate)
            || is_inside_punctuation_safe_zone(ctx.text, candidate.start)
        {
            continue;
        }
        let Some(inner_predicate) = junction.inner_predicate.as_ref() else {
            continue;
        };
        let Some(continuation) = junction.continuation_predicate.as_ref() else {
            continue;
        };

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
                "outer_subordinator",
                junction.outer_marker.canonical.clone(),
                Some(junction.outer_marker.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "inner_subordinator",
                junction.inner_marker.canonical.clone(),
                Some(junction.inner_marker.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "inner_predicate",
                inner_predicate.token.text,
                Some(inner_predicate.token.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "continuation_predicate",
                continuation.token.text,
                Some(continuation.token.span),
            ))
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "missing_comma_at_conjunction_junction".to_owned(),
                expected: vec!["comma between separable nested subordinators".to_owned()],
                observed: vec!["whitespace only".to_owned()],
                span: candidate,
            }),
        );
        out.push(issue);
    }

    Ok(out)
}
