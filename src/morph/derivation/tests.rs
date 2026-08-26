#[cfg(test)]
mod derivation_tests {
    use super::*;

    #[test]
    fn seed_model_segments_prefixed_verbs() {
        let model = RussianDerivationModel::seed();
        let parses = model.analyze_word("рассказать");
        let best = parses.first().expect("parse exists");

        assert!(best.signature().contains("Prefix:рас"));
        assert!(best.signature().contains("Root:сказ"));
        assert_ne!(best.confidence, DerivationConfidence::Low);
    }

    #[test]
    fn z_s_prefix_assimilation_suggests_expected_variant() {
        let suggestion = prefix_final_z_s_suggestion("разсказать").expect("suggestion exists");
        assert_eq!(suggestion.replacement, "рассказать");

        let suggestion = prefix_final_z_s_suggestion("расбить").expect("suggestion exists");
        assert_eq!(suggestion.replacement, "разбить");
    }

    #[test]
    fn z_s_prefix_assimilation_ignores_unmodelled_borrowed_roots() {
        assert!(prefix_final_z_s_suggestion("расист").is_none());
        assert!(prefix_final_z_s_suggestion("рассказать").is_none());
    }

    #[test]
    fn z_s_prefix_assimilation_handles_reviewed_technical_roots() {
        for (source, expected) in [
            ("разпаковать", "распаковать"),
            ("безпроводной", "беспроводной"),
            ("безшовный", "бесшовный"),
        ] {
            let suggestion = prefix_final_z_s_suggestion(source).unwrap_or_else(|| panic!("reviewed derivation: {source}"));
            assert_eq!(suggestion.replacement, expected);
        }
    }

    #[test]
    fn z_s_prefix_assimilation_requires_derived_form_for_expanded_roots() {
        for source in [
            "разпак",
            "разпаковка",
            "безпровод",
            "безпровода",
            "безпроводов",
            "безпроводник",
            "безшов",
        ] {
            assert!(
                prefix_final_z_s_suggestion(source).is_none(),
                "bare or merely inflected reviewed root must not license {source}"
            );
        }
    }

    #[test]
    fn z_s_prefix_assimilation_rejects_proper_roots() {
        assert!(prefix_final_z_s_suggestion("расмосква").is_none());
    }
    #[test]
    fn prefix_boundary_proof_requires_complete_modelled_base() {
        let model = RussianDerivationModel::seed();
        let prefix = model
            .inventory()
            .prefixes
            .iter()
            .find(|prefix| prefix.form == "с")
            .expect("с- is in seed inventory");

        assert!(
            model
                .prove_prefix_base_boundary(
                    "сиграть",
                    prefix,
                    PrefixBaseEvidence::DirectInitialIYRoot,
                )
                .is_some()
        );
        assert!(
            model
                .prove_prefix_base_boundary(
                    "сигрекс",
                    prefix,
                    PrefixBaseEvidence::DirectInitialIYRoot,
                )
                .is_none()
        );
    }

    #[test]
    fn i_y_shift_evidence_does_not_treat_homographic_root_prefixes_as_boundaries() {
        // Both words begin with letters that the old starts_with(root) guard could
        // interpret as с- + ид-/иде-. They are lexical roots, not prefixed forms.
        assert!(prefix_initial_i_y_suggestion("сидр").is_none());
        assert!(prefix_initial_i_y_suggestion("сидеть").is_none());
    }

    #[test]
    fn i_y_after_native_prefix_uses_known_base_and_exceptions() {
        for (bad, good) in [
            ("предистория", "предыстория"),
            ("сиграть", "сыграть"),
            ("разискать", "разыскать"),
            ("безидейный", "безыдейный"),
        ] {
            let suggestion = prefix_initial_i_y_suggestion(bad).expect(bad);
            assert_eq!(suggestion.replacement, good, "{bad}");
        }

        for valid in [
            "предыстория",
            "сыграть",
            "разыскать",
            "безыдейный",
            "взимать",
            "межинститутский",
            "сверхинтересный",
            "сидеть",
            "сидр",
            "синий",
        ] {
            assert!(prefix_initial_i_y_suggestion(valid).is_none(), "{valid}");
        }
    }

}
