    #[test]
    fn verb_prepositional_government_dominates_matching_generic_preposition_fix() {
        let text = "зависит от обстоятельствам";
        let mut outer = issue(
            "ru.grammar.verb_government_basic",
            Span::new(0, text.len()),
            Some("зависит от обстоятельств"),
        );
        outer.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::GovernmentConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "case_government".into(),
                expected: vec!["Genitive".into()],
                observed: vec!["Dative".into()],
                span: outer.span,
            }),
        );
        let inner_start = text.find("от").unwrap();
        let mut inner = issue(
            "ru.grammar.preposition_government_basic",
            Span::new(inner_start, text.len()),
            Some("от обстоятельств"),
        );
        inner.proof = outer.proof.clone();
        let rules = [
            policy_rule("ru.grammar.verb_government_basic", "medium", "medium"),
            policy_rule(
                "ru.grammar.preposition_government_basic",
                "medium",
                "medium",
            ),
        ];
        let trusted = trusted_rule_ids(&rules);
        let checked = [outer, inner];

        let result = apply_verified_issue_replacements(
            text,
            CheckedIssues::from_slice_for_internal_use(&checked, &trusted),
        );

        assert_eq!(result.text(), "зависит от обстоятельств");
        assert_eq!(result.applied().len(), 1);
        assert_eq!(result.applied()[0].rule_id, "ru.grammar.verb_government_basic");
        assert_eq!(
            result
                .skipped()
                .iter()
                .filter(|skip| skip.reason == FixSkipReason::Overlap)
                .count(),
            1
        );
    }

    #[test]
    fn verb_and_preposition_government_with_different_targets_remain_reject_all() {
        let text = "зависит от обстоятельствам";
        let mut outer = issue(
            "ru.grammar.verb_government_basic",
            Span::new(0, text.len()),
            Some("зависит от обстоятельств"),
        );
        outer.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::GovernmentConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "case_government".into(),
                expected: vec!["Genitive".into()],
                observed: vec!["Dative".into()],
                span: outer.span,
            }),
        );
        let inner_start = text.find("от").unwrap();
        let mut inner = issue(
            "ru.grammar.preposition_government_basic",
            Span::new(inner_start, text.len()),
            Some("от условия"),
        );
        inner.proof = outer.proof.clone();
        let rules = [
            policy_rule("ru.grammar.verb_government_basic", "medium", "medium"),
            policy_rule(
                "ru.grammar.preposition_government_basic",
                "medium",
                "medium",
            ),
        ];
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
                .filter(|skip| skip.reason == FixSkipReason::Overlap)
                .count(),
            2
        );
    }

    #[test]
    fn composed_quantity_fix_requires_exact_equivalence_and_actionable_proofs() {
        let text = "Думали о пяти проекте";
        let start = text.find("пяти").unwrap();
        for (outer_target, inner_target, confidence, accepted) in [
            ("Думали о пяти проектах", "пяти проектах", crate::syntax::SyntaxConfidence::Strong, true),
            ("Думали о пяти проектах", "пяти проектами", crate::syntax::SyntaxConfidence::Strong, false),
            ("Говорили о пяти проектах", "пяти проектах", crate::syntax::SyntaxConfidence::Strong, false),
            // A weak diagnostic is excluded before overlap resolution.
            ("Думали о пяти проектах", "пяти проектами", crate::syntax::SyntaxConfidence::Weak, true),
        ] {
            let mut outer = issue("ru.grammar.verb_government_basic", Span::new(0, text.len()), Some(outer_target));
            let mut inner = issue("ru.grammar.numeral_noun_agreement", Span::new(start, text.len()), Some(inner_target));
            for (item, kind, conf) in [
                (&mut outer, crate::syntax::DiagnosticProofKind::GovernmentConflict, crate::syntax::SyntaxConfidence::Strong),
                (&mut inner, crate::syntax::DiagnosticProofKind::QuantityConflict, confidence),
            ] {
                item.proof = Some(crate::syntax::DiagnosticProof::new(kind, conf)
                    .with_conflict(crate::syntax::DiagnosticConflict {
                        kind: "case_number_government".into(),
                        expected: vec!["number=Plural".into()],
                        observed: vec!["number=Singular".into()],
                        span: item.span,
                    }));
            }
            let rules = [
                policy_rule("ru.grammar.verb_government_basic", "medium", "medium"),
                policy_rule("ru.grammar.numeral_noun_agreement", "medium", "medium"),
            ];
            let trusted = trusted_rule_ids(&rules);
            let checked = [outer, inner];
            let result = apply_verified_issue_replacements(text, CheckedIssues::from_slice_for_internal_use(&checked, &trusted));
            assert_eq!(result.text(), if accepted { "Думали о пяти проектах" } else { text }, "{result:?}");
            if confidence == crate::syntax::SyntaxConfidence::Weak {
                assert_eq!(result.applied().len(), 1);
                assert!(result.skipped().iter().any(|item| item.rule_id == "ru.grammar.numeral_noun_agreement" && item.reason == FixSkipReason::InsufficientConfidence), "{result:?}");
            }
        }
    }
