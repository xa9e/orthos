    #[test]
    fn prefix_preserving_outer_fix_can_stage_nested_edit_without_guessing() {
        let text = "два новых баг нашли";
        let outer_text = "два новых баг";
        let result = apply_issue_replacements(
            text,
            &[
                issue(
                    "ru.test.quantity",
                    Span::new(0, outer_text.len()),
                    Some("два новых бага"),
                ),
                issue("ru.test.capital", Span::new(0, "д".len()), Some("Д")),
            ],
        );

        assert_eq!(result.text(), "два новых бага нашли");
        assert_eq!(result.applied().len(), 1);
        assert_eq!(result.applied()[0].rule_id, "ru.test.quantity");
        assert!(result.skipped().iter().any(|skip| {
            skip.rule_id == "ru.test.capital" && skip.reason == FixSkipReason::Overlap
        }));
    }

    #[test]
    fn outer_fix_that_rewrites_nested_source_still_rejects_component() {
        let text = "два новых баг нашли";
        let outer_text = "два новых баг";
        let result = apply_issue_replacements(
            text,
            &[
                issue(
                    "ru.test.outer",
                    Span::new(0, outer_text.len()),
                    Some("Два новых бага"),
                ),
                issue("ru.test.capital", Span::new(0, "д".len()), Some("Д")),
            ],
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
