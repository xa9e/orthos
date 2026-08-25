fn missing_comma_before_relative_clause_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for clause in ctx.fact_store().relative_clauses() {
        if !clause.is_actionable()
            || clause.antecedent.token.span.start >= clause.relative_pronoun.token.span.start
        {
            continue;
        }
        let span = Span::new(
            clause.antecedent.token.span.end,
            clause.relative_pronoun.token.span.start,
        );
        if span.start == span.end
            || ctx.analysis.span_overlaps_technical(clause.span)
            || ctx.analysis.span_overlaps_grammar_opaque(clause.span)
            || !seen.insert((span.start, span.end))
        {
            continue;
        }
        let gap = &ctx.text[span.start..span.end];
        if gap.contains(',')
            || gap.contains(['\n', '\r'])
            || gap.chars().any(|ch| matches!(ch, ';' | ':' | '—' | '–' | '.' | '!' | '?'))
        {
            continue;
        }
        let mut issue = mk_issue(
            rule,
            ctx,
            span,
            message.to_owned(),
            Some(format!(",{gap}")),
        );
        issue.proof = Some(relative_clause_opening_comma_proof(clause, span));
        out.push(issue);
    }
    Ok(out)
}

fn relative_clause_opening_comma_proof(
    clause: &crate::syntax::RelativeClauseCandidate<'_>,
    span: Span,
) -> crate::syntax::DiagnosticProof {
    crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::PunctuationConflict,
        clause.confidence,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_antecedent",
        clause.antecedent.token.text,
        Some(clause.antecedent.token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_pronoun",
        clause.relative_pronoun.token.text,
        Some(clause.relative_pronoun.token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_predicate",
        clause.predicate.token.text,
        Some(clause.predicate.token.span),
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "relative_clause_opening_comma".to_owned(),
        expected: vec![",".to_owned()],
        observed: vec!["missing".to_owned()],
        span,
    })
}

fn missing_comma_after_relative_clause_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for clause in ctx.fact_store().relative_clauses() {
        let Some(gap) = clause.closing_gap else {
            continue;
        };
        let Some(main_predicate) = clause.main_predicate.as_ref() else {
            continue;
        };
        if !clause.is_actionable()
            || clause.explicit_closing_comma
            || gap.start == gap.end
            || ctx.analysis.span_overlaps_technical(clause.span)
            || ctx.analysis.span_overlaps_grammar_opaque(clause.span)
        {
            continue;
        }
        let original_gap = &ctx.text[gap.start..gap.end];
        if original_gap.contains(['\n', '\r']) || !original_gap.chars().all(char::is_whitespace) {
            continue;
        }
        let mut issue = mk_issue(
            rule,
            ctx,
            gap,
            message.to_owned(),
            Some(format!(",{original_gap}")),
        );
        issue.proof = Some(relative_clause_closing_comma_proof(clause, main_predicate, gap));
        out.push(issue);
    }
    Ok(out)
}

fn relative_clause_closing_comma_proof(
    clause: &crate::syntax::RelativeClauseCandidate<'_>,
    main_predicate: &crate::syntax::MorphosyntacticTerm<'_>,
    span: Span,
) -> crate::syntax::DiagnosticProof {
    crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::PunctuationConflict,
        clause.confidence,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_pronoun",
        clause.relative_pronoun.token.text,
        Some(clause.relative_pronoun.token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_predicate",
        clause.predicate.token.text,
        Some(clause.predicate.token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "main_predicate",
        main_predicate.token.text,
        Some(main_predicate.token.span),
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "relative_clause_closing_comma".to_owned(),
        expected: vec![",".to_owned()],
        observed: vec!["missing".to_owned()],
        span,
    })
}
