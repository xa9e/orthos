include!("review_relative.rs");

fn relative_pronoun_case_role_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    if ctx.analysis.is_chat_profile {
        return Ok(review_relative_forms(rule, ctx));
    }
    let mut out = Vec::new();
    for clause in ctx.fact_store().relative_clauses() {
        let Some(expected_case) = clause.relative_role.expected_case() else {
            continue;
        };
        if !clause.is_actionable() {
            continue;
        }
        let observed_cases = clause
            .relative_pronoun
            .analyses
            .iter()
            .filter_map(|analysis| analysis.features.case)
            .collect::<BTreeSet<_>>();
        let animacy_conflict = relative_accusative_animacy_conflict(ctx, clause, expected_case);
        if observed_cases.is_empty()
            || (observed_cases.contains(&expected_case) && animacy_conflict.is_none())
        {
            continue;
        }
        let span = clause.relative_pronoun.token.span;
        if ctx.analysis.span_overlaps_technical(span)
            || ctx.analysis.span_overlaps_grammar_opaque(span)
        {
            continue;
        }
        let replacement =
            relative_pronoun_role_case_replacement(ctx, clause, expected_case);
        let mut issue = mk_issue(rule, ctx, span, message.to_owned(), replacement);
        issue.proof = Some(relative_pronoun_case_role_proof(
            clause,
            expected_case,
            &observed_cases,
            animacy_conflict.as_ref(),
            span,
        ));
        out.push(issue);
    }
    Ok(out)
}

fn relative_pronoun_case_role_proof(
    clause: &crate::syntax::RelativeClauseCandidate<'_>,
    expected_case: crate::morph::Case,
    observed_cases: &BTreeSet<crate::morph::Case>,
    animacy_conflict: Option<&(crate::morph::Animacy, BTreeSet<crate::morph::Animacy>)>,
    span: Span,
) -> crate::syntax::DiagnosticProof {
    crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::GovernmentConflict,
        clause.confidence,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_role",
        clause.relative_role.as_str(),
        Some(clause.relative_pronoun.token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_expected_case",
        format!("{expected_case:?}"),
        Some(clause.relative_pronoun.token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "antecedent",
        clause.antecedent.token.text,
        Some(clause.antecedent.token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_predicate",
        clause.predicate.token.text,
        Some(clause.predicate.token.span),
    ))
    .with_conflict(match animacy_conflict {
        Some((expected_animacy, observed_animacies)) => crate::syntax::DiagnosticConflict {
            kind: "relative_pronoun_role_case_animacy".to_owned(),
            expected: vec![format!("{expected_case:?}"), format!("{expected_animacy:?}")],
            observed: std::iter::once(format!("{expected_case:?}"))
                .chain(observed_animacies.iter().map(|animacy| format!("{animacy:?}")))
                .collect(),
            span,
        },
        None => crate::syntax::DiagnosticConflict {
            kind: "relative_pronoun_role_case".to_owned(),
            expected: vec![format!("{expected_case:?}")],
            observed: observed_cases.iter().map(|case| format!("{case:?}")).collect(),
            span,
        },
    })
}

fn relative_accusative_animacy_conflict(
    ctx: &DetectorContext<'_>,
    clause: &crate::syntax::RelativeClauseCandidate<'_>,
    expected_case: crate::morph::Case,
) -> Option<(crate::morph::Animacy, BTreeSet<crate::morph::Animacy>)> {
    if expected_case != crate::morph::Case::Accusative {
        return None;
    }
    let expected_number = relative_role_target_number(ctx, clause, expected_case)?;
    let animacy_sensitive = expected_number == crate::morph::Number::Plural
        || (expected_number == crate::morph::Number::Singular
            && unique_value(
                clause
                    .antecedent
                    .analyses
                    .iter()
                    .map(|analysis| analysis.features.gender),
            ) == Some(crate::morph::Gender::Masculine));
    if !animacy_sensitive {
        return None;
    }
    let expected_animacy = unique_value(
        clause
            .antecedent
            .analyses
            .iter()
            .map(|analysis| analysis.features.animacy),
    )?;
    let observed_animacies = clause
        .relative_pronoun
        .analyses
        .iter()
        .filter(|analysis| analysis.features.case == Some(crate::morph::Case::Accusative))
        .filter_map(|analysis| analysis.features.animacy)
        .collect::<BTreeSet<_>>();
    (!observed_animacies.is_empty() && !observed_animacies.contains(&expected_animacy))
        .then_some((expected_animacy, observed_animacies))
}

fn relative_pronoun_case_role_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for clause in ctx.fact_store().relative_clauses() {
        if clause.relative_role != crate::syntax::RelativePronounClauseRole::Unresolved
            || !clause.is_actionable()
        {
            continue;
        }
        let Some((expected_case, preposition_span, preposition)) =
            crate::syntax::relative_pronoun_unique_preposition_government_case(
                ctx.analysis.tokens(),
                clause.relative_pronoun.token_index.get(),
            )
        else {
            continue;
        };
        let observed_cases = clause
            .relative_pronoun
            .analyses
            .iter()
            .filter_map(|analysis| analysis.features.case)
            .collect::<BTreeSet<_>>();
        if observed_cases.is_empty() || observed_cases.contains(&expected_case) {
            continue;
        }
        let span = clause.relative_pronoun.token.span;
        if ctx.analysis.span_overlaps_technical(span)
            || ctx.analysis.span_overlaps_grammar_opaque(span)
        {
            continue;
        }
        let replacement = relative_pronoun_role_case_replacement(ctx, clause, expected_case);
        let mut issue = mk_issue(rule, ctx, span, message.to_owned(), replacement);
        issue.proof = Some(relative_pronoun_unique_preposition_case_proof(
            clause,
            expected_case,
            &observed_cases,
            &preposition,
            preposition_span,
            span,
        ));
        out.push(issue);
    }
    Ok(out)
}

fn relative_pronoun_unique_preposition_case_proof(
    clause: &crate::syntax::RelativeClauseCandidate<'_>,
    expected_case: crate::morph::Case,
    observed_cases: &BTreeSet<crate::morph::Case>,
    preposition: &str,
    preposition_span: Span,
    span: Span,
) -> crate::syntax::DiagnosticProof {
    crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::GovernmentConflict,
        clause.confidence,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_role",
        "prepositional_object_unique_case",
        Some(clause.relative_pronoun.token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "governing_preposition",
        preposition,
        Some(preposition_span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_expected_case",
        format!("{expected_case:?}"),
        Some(clause.relative_pronoun.token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "antecedent",
        clause.antecedent.token.text,
        Some(clause.antecedent.token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_predicate",
        clause.predicate.token.text,
        Some(clause.predicate.token.span),
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "relative_pronoun_unique_preposition_case".to_owned(),
        expected: vec![format!("{expected_case:?}")],
        observed: observed_cases.iter().map(|case| format!("{case:?}")).collect(),
        span,
    })
}
