pub fn document_abbreviation_proof(
    abbreviation: &DocumentAbbreviation,
    reason: SuppressionReason,
) -> DiagnosticProof {
    let mut proof = DiagnosticProof::new(DiagnosticProofKind::DocumentAbbreviation, SyntaxConfidence::Strong)
        .with_fact(DiagnosticFact::new(
            "abbreviation",
            abbreviation.short.clone(),
            Some(abbreviation.first_span),
        ))
        .with_fact(DiagnosticFact::new(
            "frequency",
            abbreviation.frequency.to_string(),
            Some(abbreviation.first_span),
        ));
    if let Some(expansion) = &abbreviation.expansion {
        proof = proof.with_fact(DiagnosticFact::new(
            "expansion",
            expansion.clone(),
            Some(abbreviation.first_span),
        ));
    } else {
        proof = proof.with_conflict(DiagnosticConflict {
            kind: "missing_first_mention_expansion".to_owned(),
            expected: vec!["expanded first mention".to_owned()],
            observed: vec!["bare repeated abbreviation".to_owned()],
            span: abbreviation.first_span,
        });
    }
    proof.with_suppressed_alternative(SuppressedAlternative {
        label: "known or domain-obvious abbreviation".to_owned(),
        reason,
        span: Some(abbreviation.first_span),
    })
}

pub fn document_style_proof(candidate: &DocumentStyleCandidate<'_>) -> DiagnosticProof {
    let mut proof = DiagnosticProof::new(DiagnosticProofKind::DocumentConsistency, SyntaxConfidence::Strong)
        .with_fact(DiagnosticFact::new("style_check", candidate.key, Some(candidate.span)));

    for heading in &candidate.headings {
        proof = proof.with_fact(DiagnosticFact::new(
            "heading",
            format!("{}::{:?}", heading.text, heading.style),
            Some(heading.span),
        ));
    }
    for item in &candidate.list_items {
        proof = proof.with_fact(DiagnosticFact::new(
            "list_item_marker",
            format!("{}::{:?}", item.marker, item.marker_kind),
            Some(item.span),
        ));
    }

    proof.with_conflict(DiagnosticConflict {
        kind: candidate.key.to_owned(),
        expected: vec!["consistent document style".to_owned()],
        observed: vec![candidate.key.to_owned()],
        span: candidate.span,
    })
    .with_suppressed_alternative(SuppressedAlternative {
        label: "intentional local formatting".to_owned(),
        reason: candidate.reason,
        span: Some(candidate.span),
    })
}
