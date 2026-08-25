fn homogeneous_subordinate_coordination_comma_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let graph = ctx.fact_store().clause_dependency_graph();
    let mut out = Vec::new();

    for link in graph.links().iter().filter(|link| {
        link.resolution == crate::syntax::ClauseDependencyResolution::CoordinatedDependent
            && link.is_actionable()
    }) {
        let Some(conjunction) = link.coordination_conjunction.as_ref() else {
            continue;
        };
        if !matches!(lower_ru(conjunction.text).as_str(), "и" | "или") {
            continue;
        }
        let Some(parent) = link.parent_predicate.as_ref() else {
            continue;
        };
        let Some(previous) = graph.links().iter().rev().find(|candidate| {
            candidate.id < link.id
                && candidate.is_actionable()
                && candidate.parent_predicate.as_ref().is_some_and(|candidate_parent| {
                    candidate_parent.token_index == parent.token_index
                })
                && candidate
                    .boundary_evidence_predicate
                    .as_ref()
                    .is_some_and(|predicate| predicate.token.span.end <= conjunction.span.start)
        }) else {
            continue;
        };

        let prefix = &ctx.text[..conjunction.span.start];
        let trimmed = prefix.trim_end_matches([' ', '\t']);
        let Some((comma_start, ch)) = trimmed.char_indices().next_back() else {
            continue;
        };
        if ch != ',' {
            continue;
        }
        let comma_span = Span::new(comma_start, comma_start + ch.len_utf8());
        if ctx.analysis.span_overlaps_grammar_opaque(comma_span)
            || is_inside_punctuation_safe_zone(ctx.text, comma_span.start)
        {
            continue;
        }

        let mut issue = mk_issue(
            rule,
            ctx,
            comma_span,
            message.to_owned(),
            Some(String::new()),
        );
        issue.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::PunctuationConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_fact(crate::syntax::DiagnosticFact::new(
                "shared_parent_predicate",
                parent.token.text,
                Some(parent.token.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "first_dependent_predicate",
                previous
                    .boundary_evidence_predicate
                    .as_ref()
                    .expect("actionable previous subordinate")
                    .token
                    .text,
                previous
                    .boundary_evidence_predicate
                    .as_ref()
                    .map(|term| term.token.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "coordination_conjunction",
                conjunction.text,
                Some(conjunction.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "second_subordinate_marker",
                link.marker.canonical.clone(),
                Some(link.marker.span),
            ))
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "comma_between_homogeneous_subordinate_clauses".to_owned(),
                expected: vec!["single coordinating conjunction without comma".to_owned()],
                observed: vec!["comma before conjunction".to_owned()],
                span: comma_span,
            }),
        );
        out.push(issue);
    }

    Ok(out)
}
