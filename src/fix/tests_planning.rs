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
