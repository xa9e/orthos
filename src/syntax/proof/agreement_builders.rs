pub fn agreement_edge_proof(edge: &AgreementGraphEdge<'_>) -> DiagnosticProof {
    let kind = match edge.kind {
        AgreementGraphEdgeKind::NumeralHead => DiagnosticProofKind::QuantityConflict,
        _ => DiagnosticProofKind::AgreementConflict,
    };
    let mut proof = DiagnosticProof::new(kind, edge.confidence)
        .with_fact(DiagnosticFact::new(
            "left_token",
            edge.left.token.text,
            Some(edge.left.token.span),
        ))
        .with_fact(DiagnosticFact::new(
            "right_token",
            edge.right.token.text,
            Some(edge.right.token.span),
        ))
        .with_fact(DiagnosticFact::new(
            "edge_kind",
            format!("{:?}", edge.kind),
            Some(edge.span),
        ))
        .with_blockers(edge.blockers.clone());

    if let MorphosyntacticConstraint::Agreement(check) = &edge.constraint
        && let Some(unification) = &check.unification
    {
        proof = proof.with_fact(DiagnosticFact::new(
            "feature_unification",
            unification.summary(),
            Some(edge.span),
        ));
    }
    if let Some(conflict) = diagnostic_conflict_from_constraint(&edge.constraint, edge.span) {
        proof = proof.with_conflict(conflict);
    }
    proof
}

fn agreement_conflict(
    check: &crate::morph::AgreementCheck,
    span: Span,
) -> Option<DiagnosticConflict> {
    check.is_confident_rejection().then(|| {
        let (expected, observed) = match check.relation {
            crate::morph::AgreementRelationKind::SubjectPredicate => (
                check
                    .conflicts
                    .iter()
                    .map(|conflict| conflict.left.clone())
                    .collect(),
                check
                    .conflicts
                    .iter()
                    .map(|conflict| conflict.right.clone())
                    .collect(),
            ),
            crate::morph::AgreementRelationKind::AdjectiveNoun => (
                check
                    .conflicts
                    .iter()
                    .map(|conflict| conflict.right.clone())
                    .collect(),
                check
                    .conflicts
                    .iter()
                    .map(|conflict| conflict.left.clone())
                    .collect(),
            ),
            crate::morph::AgreementRelationKind::RelativePronounAntecedent => (
                check
                    .conflicts
                    .iter()
                    .map(|conflict| conflict.left.clone())
                    .collect(),
                check
                    .conflicts
                    .iter()
                    .map(|conflict| conflict.right.clone())
                    .collect(),
            ),
        };
        DiagnosticConflict {
            kind: format!("{:?}", check.relation),
            expected,
            observed,
            span,
        }
    })
}
