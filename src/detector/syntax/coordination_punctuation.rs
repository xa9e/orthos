fn phraseological_coordination_comma_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    Ok(crate::syntax::phraseological_pair_commas(ctx.tokens())
        .into_iter()
        .map(|hit| {
            mk_issue(
                rule,
                ctx,
                hit.comma_span,
                message.to_owned(),
                Some(String::new()),
            )
        })
        .collect())
}

fn coordination_comma_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    Ok(ctx
        .fact_store()
        .punctuation_slots()
        .iter()
        .filter(|slot| slot.missing_expected_mark(PunctuationMark::Comma))
        .filter(|slot| {
            slot.evidence
                .iter()
                .any(|item| item.kind == crate::syntax::PunctuationSlotEvidenceKind::Coordination)
        })
        .map(|slot| {
            let mut issue = mk_issue(rule, ctx, slot.span, message.to_owned(), Some(", ".to_owned()));
            issue.proof = Some(punctuation_slot_proof(slot, PunctuationMark::Comma));
            issue
        })
        .collect())
}


fn repeated_coordination_comma_detector(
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

    for series in ctx.fact_store().coordination_series().iter().filter(|series| {
        series.requires_comma() && conjunctions.contains(&series.conjunction)
    }) {
        for gap in &series.missing_comma_gaps {
            if ctx.analysis.span_overlaps_grammar_opaque(*gap)
                || is_inside_visible_markdown_punctuation_safe_zone(ctx.text, gap.start)
            {
                continue;
            }
            let mut issue = mk_issue(
                rule,
                ctx,
                *gap,
                message.to_owned(),
                Some(", ".to_owned()),
            );
            let mut proof = crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::PunctuationConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_fact(crate::syntax::DiagnosticFact::new(
                "repeated_conjunction",
                series.conjunction.clone(),
                Some(series.leading_conjunction.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "coordination_role",
                format!("{:?}", series.role),
                Some(series.leading_conjunction.span),
            ));
            if let Some(context) = &series.context_head {
                proof = proof.with_fact(crate::syntax::DiagnosticFact::new(
                    "coordination_context_head",
                    context.token.text,
                    Some(context.token.span),
                ));
            }
            if let Some(first) = series.members.first() {
                proof = proof.with_fact(crate::syntax::DiagnosticFact::new(
                    "first_homogeneous_member",
                    first.token.text,
                    Some(first.token.span),
                ));
            }
            if let Some(last) = series.members.last() {
                proof = proof.with_fact(crate::syntax::DiagnosticFact::new(
                    "last_homogeneous_member",
                    last.token.text,
                    Some(last.token.span),
                ));
            }
            issue.proof = Some(proof.with_conflict(crate::syntax::DiagnosticConflict {
                kind: "missing_comma_before_repeated_coordination_conjunction".to_owned(),
                expected: vec!["comma before repeated conjunction".to_owned()],
                observed: vec!["whitespace only".to_owned()],
                span: *gap,
            }));
            out.push(issue);
        }
    }
    Ok(out)
}
