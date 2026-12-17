    #[test]
    fn applies_non_overlapping_cyrillic_edits_in_reverse_offset_order() {
        let text = "Девочка пришёл. Два дом.";
        let subject = Span::new(0, "Девочка пришёл".len());
        let quantity_start = text.find("Два дом").expect("fixture phrase");
        let quantity = Span::new(quantity_start, quantity_start + "Два дом".len());
        let result = apply_issue_replacements(
            text,
            &[
                issue("ru.test.subject", subject, Some("Девочка пришла")),
                issue("ru.test.quantity", quantity, Some("Два дома")),
            ],
        );

        assert_eq!(result.text(), "Девочка пришла. Два дома.");
        assert_eq!(result.applied().len(), 2);
        assert!(result.skipped().is_empty());
    }

    fn policy_rule(id: &str, confidence: &str, risk: &str) -> Rule {
        serde_yaml_ng::from_str(&format!(
            r#"
id: {id}
title: Policy fixture
domain: typography
level: basic
status: implemented
severity: warning
source_refs: [project_internal]
detector:
  kind: regex
  pattern: x
  message: x
  replacement: y
examples:
  valid: [y]
  invalid: [x]
confidence: {confidence}
false_positive_risk: {risk}
"#
        ))
        .expect("policy fixture parses")
    }

    #[test]
    fn verified_policy_accepts_high_confidence_low_risk_surface_fix() {
        let text = "x";
        let issue = issue("ru.test.surface", Span::new(0, 1), Some("y"));
        let rule = policy_rule("ru.test.surface", "high", "low");

        let rules = [rule];
        let trusted = trusted_rule_ids(&rules);
        let checked = [issue];
        let result = apply_verified_issue_replacements(
            text,
            CheckedIssues::from_slice_for_internal_use(&checked, &trusted),
        );

        assert_eq!(result.text(), "y");
        assert_eq!(result.applied().len(), 1);
        assert!(result.skipped().is_empty());
    }

    #[test]
    fn verified_policy_rejects_unproven_medium_confidence_fix() {
        let text = "x";
        let issue = issue("ru.test.medium", Span::new(0, 1), Some("y"));
        let rule = policy_rule("ru.test.medium", "medium", "medium");

        let rules = [rule];
        let trusted = trusted_rule_ids(&rules);
        let checked = [issue];
        let result = apply_verified_issue_replacements(
            text,
            CheckedIssues::from_slice_for_internal_use(&checked, &trusted),
        );

        assert_eq!(result.text(), "x");
        let editor = apply_editor_issue_replacements(
            text,
            CheckedIssues::from_slice_for_internal_use(&checked, &trusted),
        );
        assert!(editor.applied().is_empty());
        assert!(result.applied().is_empty());
        assert_eq!(
            result.skipped()[0].reason,
            FixSkipReason::InsufficientConfidence
        );
    }

    #[test]
    fn verified_policy_accepts_actionable_proof_despite_conservative_rule_metadata() {
        let text = "x";
        let mut issue = issue("ru.test.proven", Span::new(0, 1), Some("y"));
        issue.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::AgreementConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "fixture".to_owned(),
                expected: vec!["y".to_owned()],
                observed: vec!["x".to_owned()],
                span: Span::new(0, 1),
            }),
        );
        let rule = policy_rule("ru.test.proven", "low", "high");

        let rules = [rule];
        let trusted = trusted_rule_ids(&rules);
        let checked = [issue];
        let result = apply_verified_issue_replacements(
            text,
            CheckedIssues::from_slice_for_internal_use(&checked, &trusted),
        );

        assert_eq!(result.text(), "y");
        assert_eq!(result.applied().len(), 1);
    }

    #[test]
    fn review_scope_vetoes_bulk_and_binds_the_tappable_edit_to_checked_text() {
        use crate::syntax::{DiagnosticConflict, DiagnosticProof, DiagnosticProofKind, SyntaxConfidence};

        let text = "ты слово";
        let span = Span::new("ты ".len(), text.len());
        let mut candidate = issue("ru.test.review", span, Some("замена"));
        let proof = DiagnosticProof::new(DiagnosticProofKind::LexicalConflict, SyntaxConfidence::Strong)
            .with_conflict(DiagnosticConflict {
                kind: "fixture".to_owned(),
                expected: vec!["замена".to_owned()],
                observed: vec!["слово".to_owned()],
                span,
            })
            .for_editor_review(Span::new(0, text.len()), text);
        assert!(proof.is_review_only());
        assert!(!proof.is_actionable());
        let blocked_proof = proof.clone().with_blockers([crate::SuppressionReason::AmbiguousMorphology]);
        assert!(!blocked_proof.matches_editor_review(text, span, "замена"));
        candidate.proof = Some(proof);
        let trusted = BTreeSet::from([candidate.rule_id.clone()]);
        let mut items = [candidate];
        let checked = CheckedIssues::from_slice_for_internal_use(&items, &trusted);
        assert_eq!(apply_verified_issue_replacements(text, checked).text(), text);
        assert_eq!(apply_editor_issue_replacements(text, checked).text(), "ты замена");
        for stale in ["мы слово", "ты снова", "", "ты с", "ты словом", "ты слово.ру"] {
            assert!(apply_editor_issue_replacements(stale, checked).applied().is_empty());
        }
        items[0].replacement = Some("другое".to_owned());
        let checked = CheckedIssues::from_slice_for_internal_use(&items, &trusted);
        assert!(apply_editor_issue_replacements(text, checked).applied().is_empty());
    }

    #[test]
    fn editor_government_authority_is_restricted_to_a_bound_dative_noun() {
        use crate::syntax::{DiagnosticConflict, DiagnosticProof, DiagnosticProofKind, SyntaxConfidence};

        let text = "согласно приказа";
        let target = Span::new("согласно ".len(), text.len());
        let scope = Span::new(0, text.len());
        let proof = |kind: &str, scope| {
            DiagnosticProof::new(DiagnosticProofKind::GovernmentConflict, SyntaxConfidence::Strong)
                .with_conflict(DiagnosticConflict {
                    kind: kind.to_owned(),
                    expected: vec!["приказу".into()],
                    observed: vec!["приказа".into()],
                    span: target,
                })
                .for_editor_review(scope, text)
        };
        let dative = proof(DiagnosticProof::REVIEW_DATIVE_FORM, scope);
        assert!(dative.matches_editor_review(text, target, "приказу"));
        assert!(!dative.is_actionable());
        assert!(!dative.matches_editor_review(text, target, "приказом"));
        assert!(!proof("case_government", scope).matches_editor_review(text, target, "приказу"));
        assert!(!proof(DiagnosticProof::REVIEW_DATIVE_FORM, target)
            .matches_editor_review(text, target, "приказу"));
    }
