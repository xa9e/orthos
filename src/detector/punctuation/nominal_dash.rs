fn inanimate_proper_nominal_dash_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for core in ctx
        .fact_store()
        .zero_copula_nominal_cores()
        .iter()
        .filter(|core| core.requires_dash())
    {
        if core.evidence
            != crate::syntax::ZeroCopulaNominalEvidence::InanimateProperSubjectCommonNominativePredicate
            || core.clause_start != crate::syntax::ZeroCopulaClauseStart::SentenceInitial
            || ctx.analysis.span_overlaps_technical(core.span)
            || ctx.analysis.span_overlaps_grammar_opaque(core.separator_span)
        {
            continue;
        }
        let mut issue = mk_issue(
            rule,
            ctx,
            core.separator_span,
            message.to_owned(),
            Some(" — ".to_owned()),
        );
        issue.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::PunctuationConflict,
                core.confidence,
            )
            .with_fact(crate::syntax::DiagnosticFact::new(
                "zero_copula_subject",
                core.subject.token.text,
                Some(core.subject.token.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "zero_copula_nominal_predicate",
                core.predicate.token.text,
                Some(core.predicate.token.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "zero_copula_evidence",
                format!("{:?}", core.evidence),
                Some(core.span),
            ))
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "missing_dash_inanimate_proper_nominal_predicate".to_owned(),
                expected: vec!["dash between nominative subject and nominal predicate".to_owned()],
                observed: vec!["whitespace only".to_owned()],
                span: core.separator_span,
            }),
        );
        out.push(issue);
    }
    Ok(out)
}
