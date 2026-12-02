    #[test]
    fn rejects_whole_overlap_component_instead_of_guessing() {
        let text = "красивый машина";
        let result = apply_issue_replacements(
            text,
            &[
                issue(
                    "ru.test.phrase",
                    Span::new(0, text.len()),
                    Some("красивая машина"),
                ),
                issue(
                    "ru.test.word",
                    Span::new(0, "красивый".len()),
                    Some("красивая"),
                ),
            ],
        );

        assert_eq!(result.text(), text);
        assert!(result.applied().is_empty());
        assert_eq!(
            result
                .skipped()
                .iter()
                .filter(|item| item.reason == FixSkipReason::Overlap)
                .count(),
            2
        );
    }

    #[test]
    fn trusted_rule_policy_does_not_promote_weak_proof_tag_to_overlap_authority() {
        let text = "Согласно новый приказа";
        let mut government = issue(
            "ru.test.government",
            Span::new(0, text.len()),
            Some("Согласно новому приказу"),
        );
        government.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::GovernmentConflict,
                crate::syntax::SyntaxConfidence::Weak,
            )
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "case_government".into(),
                expected: vec!["Dative".into()],
                observed: vec!["Genitive".into()],
                span: government.span,
            }),
        );
        let modifier_start = text.find("новый").unwrap();
        let mut agreement = issue(
            "ru.test.agreement",
            Span::new(modifier_start, text.len()),
            Some("нового приказа"),
        );
        agreement.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::AgreementConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "AdjectiveNoun".into(),
                expected: vec!["Nominative".into()],
                observed: vec!["Genitive".into()],
                span: agreement.span,
            }),
        );
        let rules = [
            policy_rule("ru.test.government", "high", "low"),
            policy_rule("ru.test.agreement", "high", "low"),
        ];

        let trusted = trusted_rule_ids(&rules);
        let checked = [government, agreement];
        let result = apply_verified_issue_replacements(
            text,
            CheckedIssues::from_slice_for_internal_use(&checked, &trusted),
        );

        assert_eq!(result.text(), text);
        assert!(result.applied().is_empty());
        assert_eq!(
            result
                .skipped()
                .iter()
                .filter(|item| item.reason == FixSkipReason::Overlap)
                .count(),
            2
        );
    }

    #[test]
    fn verified_government_fix_dominates_nested_agreement_fix() {
        let text = "Согласно новый приказа";
        let mut government = issue(
            "ru.test.government",
            Span::new(0, text.len()),
            Some("Согласно новому приказу"),
        );
        government.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::GovernmentConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "case_government".into(),
                expected: vec!["Dative".into()],
                observed: vec!["Genitive".into()],
                span: government.span,
            }),
        );
        let modifier_start = text.find("новый").unwrap();
        let mut agreement = issue(
            "ru.test.agreement",
            Span::new(modifier_start, text.len()),
            Some("нового приказа"),
        );
        agreement.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::AgreementConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "AdjectiveNoun".into(),
                expected: vec!["Nominative".into()],
                observed: vec!["Genitive".into()],
                span: agreement.span,
            }),
        );
        let rules = [
            policy_rule("ru.test.government", "medium", "medium"),
            policy_rule("ru.test.agreement", "medium", "medium"),
        ];

        let trusted = trusted_rule_ids(&rules);
        let checked = [government, agreement];
        let result = apply_verified_issue_replacements(
            text,
            CheckedIssues::from_slice_for_internal_use(&checked, &trusted),
        );

        assert_eq!(result.text(), "Согласно новому приказу");
        assert_eq!(result.applied().len(), 1);
        assert_eq!(result.applied()[0].rule_id, "ru.test.government");
        assert_eq!(
            result
                .skipped()
                .iter()
                .filter(|item| item.reason == FixSkipReason::Overlap)
                .count(),
            1
        );
    }

    #[test]
    fn verified_outer_nominal_modifier_fix_dominates_nested_same_rule_fix() {
        let text = "Новый важный книга";
        let rule_id = "ru.grammar.nominal_group_modifier_agreement_basic";
        let mut outer = issue(
            rule_id,
            Span::new(0, text.len()),
            Some("Новая важный книга"),
        );
        outer.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::AgreementConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "AdjectiveNoun".into(),
                expected: vec!["Feminine".into()],
                observed: vec!["Masculine".into()],
                span: outer.span,
            }),
        );
        let inner_start = text.find("важный").unwrap();
        let mut inner = issue(
            rule_id,
            Span::new(inner_start, text.len()),
            Some("важная книга"),
        );
        inner.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::AgreementConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "AdjectiveNoun".into(),
                expected: vec!["Feminine".into()],
                observed: vec!["Masculine".into()],
                span: inner.span,
            }),
        );
        let rules = [policy_rule(rule_id, "medium", "medium")];
        let trusted = trusted_rule_ids(&rules);
        let checked = [outer, inner];

        let result = apply_verified_issue_replacements(
            text,
            CheckedIssues::from_slice_for_internal_use(&checked, &trusted),
        );

        assert_eq!(result.text(), "Новая важный книга");
        assert_eq!(result.applied().len(), 1);
        assert_eq!(result.applied()[0].span, Span::new(0, text.len()));
        assert_eq!(
            result
                .skipped()
                .iter()
                .filter(|item| item.reason == FixSkipReason::Overlap)
                .count(),
            1
        );
    }

    #[test]
    fn nested_agreement_overlap_for_other_rule_still_rejects_whole_component() {
        let text = "Новый важный книга";
        let mut outer = issue(
            "ru.test.other_agreement",
            Span::new(0, text.len()),
            Some("Новая важный книга"),
        );
        outer.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::AgreementConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "AdjectiveNoun".into(),
                expected: vec!["Feminine".into()],
                observed: vec!["Masculine".into()],
                span: outer.span,
            }),
        );
        let inner_start = text.find("важный").unwrap();
        let mut inner = issue(
            "ru.test.other_agreement",
            Span::new(inner_start, text.len()),
            Some("важная книга"),
        );
        inner.proof = outer.proof.clone();
        let rules = [policy_rule("ru.test.other_agreement", "medium", "medium")];
        let trusted = trusted_rule_ids(&rules);
        let checked = [outer, inner];

        let result = apply_verified_issue_replacements(
            text,
            CheckedIssues::from_slice_for_internal_use(&checked, &trusted),
        );
        assert_eq!(result.text(), text);
        assert!(result.applied().is_empty());
        assert_eq!(
            result
                .skipped()
                .iter()
                .filter(|item| item.reason == FixSkipReason::Overlap)
                .count(),
            2
        );
    }

    #[test]
    fn closure_obligation_counts_only_overlap_connected_to_applied_component() {
        let applied = vec![AppliedFix {
            rule_id: crate::corpus::RuleId::new(
                "ru.grammar.nominal_group_modifier_agreement_basic",
            )
            .unwrap(),
            span: Span::new(0, 20),
            replacement: "x".into(),
        }];
        let skipped = vec![
            SkippedFix {
                rule_id: applied[0].rule_id.clone(),
                span: Span::new(8, 20),
                reason: FixSkipReason::Overlap,
            },
            SkippedFix {
                rule_id: crate::corpus::RuleId::new("ru.test.unrelated").unwrap(),
                span: Span::new(40, 50),
                reason: FixSkipReason::Overlap,
            },
        ];

        let required = closure_terminal_required_decreases(&applied, &skipped);
        assert_eq!(required.get(applied[0].rule_id.as_str()), Some(&2));
        assert!(!required.contains_key("ru.test.unrelated"));
    }

    #[test]
    fn comma_spacing_dominance_requires_exact_range_and_actionable_proof() {
        let text = "Он  ушёл";
        let span = Span::new("Он".len(), "Он  ".len());
        let spacing = issue("ru.typography.multiple_spaces", span, Some(" "));
        let mut comma = issue("ru.test.comma", span, Some(", "));
        comma.proof = Some(crate::syntax::DiagnosticProof::new(
            crate::syntax::DiagnosticProofKind::PunctuationConflict,
            crate::syntax::SyntaxConfidence::Strong,
        ).with_conflict(crate::syntax::DiagnosticConflict {
            kind: "missing_comma".into(),
            expected: vec![",".into()],
            observed: vec!["whitespace".into()],
            span,
        }));
        let trusted = trusted_rule_ids(&[
            policy_rule("ru.typography.multiple_spaces", "high", "low"),
            policy_rule("ru.test.comma", "high", "low"),
            policy_rule("ru.test.competing", "high", "low"),
        ]);
        let candidates = [spacing.clone(), comma.clone()];
        let fixed = apply_verified_issue_replacements(
            text, CheckedIssues::from_slice_for_internal_use(&candidates, &trusted),
        );
        assert_eq!(fixed.text(), "Он, ушёл");
        assert_eq!(fixed.applied().len(), 1);
        let competing = issue("ru.test.competing", span, Some(" — "));
        let candidates = [spacing.clone(), comma.clone(), competing];
        let fixed = apply_verified_issue_replacements(
            text, CheckedIssues::from_slice_for_internal_use(&candidates, &trusted),
        );
        assert_eq!(fixed.text(), text);
        assert!(fixed.applied().is_empty());
        comma.proof = None;
        let candidates = [spacing, comma];
        let fixed = apply_verified_issue_replacements(
            text, CheckedIssues::from_slice_for_internal_use(&candidates, &trusted),
        );
        assert_eq!(fixed.text(), text);
        assert!(fixed.applied().is_empty());
    }
