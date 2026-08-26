fn compound_sentence_comma_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    conjunctions: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let conjunctions = conjunctions
        .iter()
        .map(|value| lower_ru(value))
        .collect::<HashSet<_>>();
    let mut out = Vec::new();

    for link in ctx.fact_store().clause_coordination_links().iter().filter(|link| {
        let conjunction = lower_ru(link.conjunction.text);
        link.requires_comma()
            && conjunctions.contains(&conjunction)
            && (conjunction != "и" || compound_link_has_two_finite_predicate_cores(ctx, link))
    }) {
        let candidate = link.separator_gap;
        if candidate.start >= candidate.end
            || ctx.text[candidate.start..candidate.end].contains(['\n', '\r'])
            || !ctx.text[candidate.start..candidate.end]
                .chars()
                .all(char::is_whitespace)
            || ctx.analysis.span_overlaps_grammar_opaque(candidate)
            || clause_coordination_evidence_overlaps_grammar_opaque(ctx, link)
        {
            continue;
        }
        let mut issue = mk_issue(
            rule,
            ctx,
            candidate,
            message.to_owned(),
            Some(", ".to_owned()),
        );
        issue.proof = Some(compound_coordination_proof(
            link,
            "missing_comma_between_independent_clauses",
            candidate,
        ));
        out.push(issue);
    }
    Ok(out)
}


fn compound_link_has_two_finite_predicate_cores(
    ctx: &DetectorContext<'_>,
    link: &crate::syntax::ClauseCoordinationLink<'_>,
) -> bool {
    let cores = ctx.fact_store().predicate_cores();
    [
        link.left_predicate.token_index,
        link.right_predicate.token_index,
    ]
    .into_iter()
    .all(|predicate_index| {
        cores.iter().any(|core| {
            core.predicate.token_index == predicate_index
                && core.is_actionable()
                && core.is_finite_verbal()
        })
    })
}

fn common_element_compound_comma_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    conjunctions: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let conjunctions = conjunctions
        .iter()
        .map(|value| lower_ru(value))
        .collect::<HashSet<_>>();
    let mut out = Vec::new();

    for link in ctx.fact_store().clause_coordination_links().iter().filter(|link| {
        link.forbids_comma_due_to_common_element()
            && conjunctions.contains(&lower_ru(link.conjunction.text))
    }) {
        let Some(comma_span) = link.comma_span else {
            continue;
        };
        if ctx.analysis.span_overlaps_grammar_opaque(comma_span)
            || clause_coordination_evidence_overlaps_grammar_opaque(ctx, link)
            || is_inside_visible_markdown_punctuation_safe_zone(ctx.text, comma_span.start)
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
        issue.proof = Some(compound_coordination_proof(
            link,
            "comma_with_proven_common_initial_element",
            comma_span,
        ));
        out.push(issue);
    }
    Ok(out)
}


fn clause_coordination_evidence_overlaps_grammar_opaque(
    ctx: &DetectorContext<'_>,
    link: &crate::syntax::ClauseCoordinationLink<'_>,
) -> bool {
    ctx.analysis
        .span_overlaps_grammar_opaque(link.left_predicate.token.span)
        || ctx
            .analysis
            .span_overlaps_grammar_opaque(link.right_predicate.token.span)
        || ctx
            .analysis
            .span_overlaps_grammar_opaque(link.conjunction.span)
        || link.common_element.as_ref().is_some_and(|common| {
            ctx.analysis.span_overlaps_grammar_opaque(common.span)
        })
}

fn compound_coordination_proof(
    link: &crate::syntax::ClauseCoordinationLink<'_>,
    conflict_kind: &str,
    span: Span,
) -> crate::syntax::DiagnosticProof {
    let mut proof = crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::PunctuationConflict,
        crate::syntax::SyntaxConfidence::Strong,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "left_predicate",
        link.left_predicate.token.text,
        Some(link.left_predicate.token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "coordination_conjunction",
        link.conjunction.text,
        Some(link.conjunction.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "right_predicate",
        link.right_predicate.token.text,
        Some(link.right_predicate.token.span),
    ));
    if let Some(common) = &link.common_element {
        proof = proof.with_fact(crate::syntax::DiagnosticFact::new(
            "common_initial_element",
            common.surface.clone(),
            Some(common.span),
        ));
    }
    proof.with_conflict(crate::syntax::DiagnosticConflict {
        kind: conflict_kind.to_owned(),
        expected: vec![format!("{:?}", link.kind)],
        observed: vec![if link.comma_span.is_some() {
            "comma".to_owned()
        } else {
            "no comma".to_owned()
        }],
        span,
    })
}
