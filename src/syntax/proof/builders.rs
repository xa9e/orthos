pub fn government_frame_proof(frame: &GovernmentFrame<'_>) -> DiagnosticProof {
    let proof_kind = if frame.kind == GovernmentFrameKind::Numeral {
        DiagnosticProofKind::QuantityConflict
    } else {
        DiagnosticProofKind::GovernmentConflict
    };
    let conflict_kind = if frame.kind == GovernmentFrameKind::Numeral {
        "quantity_government"
    } else if !frame.expected_numbers.is_empty() {
        "case_number_government"
    } else {
        "case_government"
    };
    let mut proof = DiagnosticProof::new(proof_kind, frame.confidence)
        .with_fact(DiagnosticFact::new(
            "governor",
            frame.governor.token.text,
            Some(frame.governor.token.span),
        ))
        .with_fact(DiagnosticFact::new(
            "dependent",
            frame.dependent.token.text,
            Some(frame.dependent.token.span),
        ))
        .with_fact(DiagnosticFact::new(
            "frame_kind",
            format!("{:?}", frame.kind),
            Some(frame.span),
        ))
        .with_fact(DiagnosticFact::new(
            "frame_source",
            format!("{:?}", frame.source),
            Some(frame.span),
        ));

    if let Some(model_ref) = &frame.model_ref {
        proof = proof.with_fact(DiagnosticFact::new(
            "model_lemma",
            model_ref.lemma(),
            Some(frame.span),
        ));
        if let Some(complement_kind) = model_ref.complement_kind() {
            proof = proof.with_fact(DiagnosticFact::new(
                "model_complement_kind",
                format!("{complement_kind:?}"),
                Some(frame.span),
            ));
        }
        if let Some(complement_kind) = model_ref.adjective_complement_kind() {
            proof = proof.with_fact(DiagnosticFact::new(
                "model_adjective_complement_kind",
                format!("{complement_kind:?}"),
                Some(frame.span),
            ));
        }
        if let Some(preposition) = model_ref.preposition() {
            proof = proof.with_fact(DiagnosticFact::new(
                "model_preposition",
                preposition,
                Some(frame.span),
            ));
        }
        if let Some(source_id) = model_ref.source_id() {
            proof = proof.with_fact(DiagnosticFact::new(
                "model_source_id",
                source_id.to_string(),
                Some(frame.span),
            ));
        }
    }

    if frame.kind != GovernmentFrameKind::Numeral && !frame.expected_numbers.is_empty() {
        proof = proof.with_fact(DiagnosticFact::new(
            "expected_number",
            frame.expected_numbers.iter().map(|number| format!("{number:?}")).collect::<Vec<_>>().join(", "),
            Some(frame.dependent.token.span),
        )).with_fact(DiagnosticFact::new(
            "observed_number",
            frame.observed_numbers.iter().map(|number| format!("{number:?}")).collect::<Vec<_>>().join(", "),
            Some(frame.dependent.token.span),
        ));
    }
    let (expected, observed) = if frame.kind == GovernmentFrameKind::Numeral || !frame.expected_numbers.is_empty() {
        (
            frame
                .expected_cases
                .iter()
                .map(|case| format!("case={case:?}"))
                .chain(
                    frame
                        .expected_numbers
                        .iter()
                        .map(|number| format!("number={number:?}")),
                )
                .collect(),
            frame
                .observed_cases
                .iter()
                .map(|case| format!("case={case:?}"))
                .chain(
                    frame
                        .observed_numbers
                        .iter()
                        .map(|number| format!("number={number:?}")),
                )
                .collect(),
        )
    } else {
        (
            frame
                .expected_cases
                .iter()
                .map(|case| format!("{case:?}"))
                .collect(),
            frame
                .observed_cases
                .iter()
                .map(|case| format!("{case:?}"))
                .collect(),
        )
    };

    proof
        .with_conflict(DiagnosticConflict {
            kind: conflict_kind.to_owned(),
            expected,
            observed,
            span: frame.span,
        })
        .with_blockers(frame.blockers.clone())
}


pub fn punctuation_slot_proof(slot: &PunctuationSlot<'_>, expected: PunctuationMark) -> DiagnosticProof {
    let mut proof = DiagnosticProof::new(DiagnosticProofKind::BoundarySuppression, slot_confidence(slot))
        .with_fact(DiagnosticFact::new(
            "left_token",
            slot.left_token.text,
            Some(slot.left_token.span),
        ))
        .with_fact(DiagnosticFact::new(
            "right_token",
            slot.right_token.text,
            Some(slot.right_token.span),
        ))
        .with_fact(DiagnosticFact::new(
            "boundary_strength",
            format!("{:?}", slot.boundary_strength),
            Some(slot.span),
        ))
        .with_fact(DiagnosticFact::new(
            "slot_explanation",
            slot.explanation.clone(),
            Some(slot.span),
        ))
        .with_fact(DiagnosticFact::new(
            "expected_mark",
            format!("{expected:?}"),
            Some(slot.span),
        ))
        .with_blockers(slot.blockers.clone());

    for evidence in &slot.evidence {
        proof = proof.with_fact(DiagnosticFact::new(
            format!("punctuation_evidence::{:?}", evidence.kind),
            evidence.message.clone(),
            evidence.span,
        ));
    }

    if slot.missing_expected_mark(expected) {
        proof = proof.with_conflict(DiagnosticConflict {
            kind: "missing_punctuation_mark".to_owned(),
            expected: vec![format!("{expected:?}")],
            observed: slot.existing_marks.iter().map(|mark| format!("{mark:?}")).collect(),
            span: slot.span,
        });
    }

    for mark in &slot.forbidden_marks {
        proof = proof.with_suppressed_alternative(SuppressedAlternative {
            label: format!("forbidden {mark:?}"),
            reason: SuppressionReason::UnsafeBoundary,
            span: Some(slot.span),
        });
    }
    proof
}

fn slot_confidence(slot: &PunctuationSlot<'_>) -> SyntaxConfidence {
    match slot.boundary_strength {
        PunctuationBoundaryStrength::Strong => SyntaxConfidence::Strong,
        PunctuationBoundaryStrength::Medium => SyntaxConfidence::Weak,
        PunctuationBoundaryStrength::Weak | PunctuationBoundaryStrength::None => SyntaxConfidence::Weak,
        PunctuationBoundaryStrength::Unsafe => SyntaxConfidence::Ambiguous,
    }
}

fn diagnostic_conflict_from_constraint(
    constraint: &MorphosyntacticConstraint,
    span: Span,
) -> Option<DiagnosticConflict> {
    match constraint {
        MorphosyntacticConstraint::Agreement(check) => agreement_conflict(check, span),
        MorphosyntacticConstraint::Quantity(check) => quantity_conflict(check, span),
        MorphosyntacticConstraint::Government(check) => government_conflict(check, span),
        MorphosyntacticConstraint::Unknown { .. } => None,
    }
}

fn quantity_conflict(
    check: &crate::morph::QuantityAgreementCheck,
    span: Span,
) -> Option<DiagnosticConflict> {
    check.conflict.as_ref().map(|conflict| DiagnosticConflict {
        kind: format!("{:?}", check.relation),
        expected: [format!("class={:?}", conflict.numeral_class)]
            .into_iter()
            .chain(
                conflict
                    .expected_cases
                    .iter()
                    .map(|case| format!("case={case:?}")),
            )
            .chain(
                conflict
                    .expected_numbers
                    .iter()
                    .map(|number| format!("number={number:?}")),
            )
            .collect(),
        observed: conflict
            .observed_cases
            .iter()
            .map(|case| format!("case={case:?}"))
            .chain(
                conflict
                    .observed_numbers
                    .iter()
                    .map(|number| format!("number={number:?}")),
            )
            .collect(),
        span,
    })
}

fn government_conflict(
    check: &crate::morph::GovernmentCheck,
    span: Span,
) -> Option<DiagnosticConflict> {
    check.conflict.as_ref().map(|conflict| DiagnosticConflict {
        kind: format!("{:?}", check.relation),
        expected: conflict.expected.cases.iter().map(|case| format!("{case:?}")).collect(),
        observed: conflict.observed_cases.iter().map(|case| format!("{case:?}")).collect(),
        span,
    })
}
