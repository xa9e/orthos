mod whole_readings {
    use super::*;
    use AgreementFeatureKind as F;
    use AgreementRelationKind::*;
    use MorphCompatibility::*;
    use PartOfSpeech::*;

    fn reading(pos: PartOfSpeech, tags: &str) -> MorphAnalysis {
        MorphAnalysis::new("форма", "лемма", pos, MorphFeatures::parse(tags))
    }

    fn check(
        relation: AgreementRelationKind,
        lhs: &[MorphAnalysis],
        rhs: &[MorphAnalysis],
        expected: MorphCompatibility,
    ) -> AgreementCheck {
        let support = agreement_reading_support(relation, lhs, rhs);
        let proof = feature_unification_agreement_check(relation, lhs, rhs);
        assert_eq!(support.compatibility, expected, "{support:?}");
        assert_eq!(proof.compatibility, expected, "{proof:?}");
        assert_eq!(proof.is_confident_rejection(), expected == Incompatible);
        let mut left = lhs.to_vec();
        let mut right = rhs.to_vec();
        left.reverse();
        right.reverse();
        assert_eq!(
            proof,
            feature_unification_agreement_check(relation, &left, &right)
        );
        proof
    }

    #[test]
    fn number_and_person_cannot_come_from_different_subjects() {
        let subjects = [
            reading(Pronoun, "nomn|sing|1per"),
            reading(Pronoun, "nomn|plur|3per"),
        ];
        let predicate = [reading(Verb, "sing|pres|3per")];
        let proof = check(SubjectPredicate, &subjects, &predicate, Incompatible);
        assert_eq!(
            proof
                .conflicts
                .iter()
                .map(|c| c.feature)
                .collect::<Vec<_>>(),
            [F::Number, F::Person]
        );
        let evidence = agreement_reading_support(SubjectPredicate, &subjects, &predicate);
        assert_eq!(evidence.conflicting_pairs, 2);
        assert_eq!(evidence.compatible_pairs + evidence.unknown_pairs, 0);
    }

    #[test]
    fn two_incomplete_readings_do_not_make_one_complete_witness() {
        let subjects = [
            reading(Pronoun, "nomn|sing"),
            reading(Pronoun, "nomn|3per"),
            reading(Pronoun, "nomn|plur|3per"),
        ];
        let predicate = [reading(Verb, "sing|pres|3per")];
        let proof = check(SubjectPredicate, &subjects, &predicate, Unknown);
        assert_eq!(proof.unknown_features, [F::Number, F::Person]);
        assert!(proof.conflicts.is_empty());
        let evidence = agreement_reading_support(SubjectPredicate, &subjects, &predicate);
        assert_eq!(
            (
                evidence.compatible_pairs,
                evidence.unknown_pairs,
                evidence.conflicting_pairs
            ),
            (0, 2, 1)
        );
    }

    #[test]
    fn present_witness_does_not_inherit_gender_from_past_homonym() {
        let subject = [reading(Noun, "nomn|masc|sing")];
        let predicates = [
            reading(Verb, "sing|past|femn"),
            reading(Verb, "sing|past"),
            reading(Verb, "sing|pres|3per"),
        ];
        let proof = check(SubjectPredicate, &subject, &predicates, Compatible);
        assert!(proof.unknown_features.is_empty());
        let evidence = agreement_reading_support(SubjectPredicate, &subject, &predicates);
        assert_eq!(
            (
                evidence.compatible_pairs,
                evidence.unknown_pairs,
                evidence.conflicting_pairs
            ),
            (1, 1, 1)
        );
    }

    #[test]
    fn plural_witness_ignores_singular_gender_in_another_reading() {
        let modifier = [
            reading(Adjective, "nomn|sing|femn"),
            reading(Adjective, "nomn|plur"),
        ];
        let noun = [reading(Noun, "nomn|plur|masc")];
        let proof = check(AdjectiveNoun, &modifier, &noun, Compatible);
        assert!(proof.unification.unwrap().steps.iter().any(|s| {
            s.feature == F::Gender && s.status == FeatureUnificationStatus::NotApplicable
        }));
    }

    #[test]
    fn relative_cannot_borrow_gender_from_plural_noun_homonym() {
        let antecedents = [
            reading(Noun, "nomn|sing|femn"),
            reading(Noun, "nomn|plur|masc"),
        ];
        let relative = [MorphAnalysis::new(
            "которому",
            "который",
            Adjective,
            MorphFeatures::parse("datv|sing|masc"),
        )];
        let proof = check(
            RelativePronounAntecedent,
            &antecedents,
            &relative,
            Incompatible,
        );
        assert!(proof.conflicts.iter().any(|c| c.feature == F::Gender));
        assert!(!proof.conflicts.iter().any(|c| c.feature == F::Case));
    }

    #[test]
    fn accusative_is_proven_by_animacy_not_a_synthetic_empty_case_conflict() {
        let modifier = [
            reading(Adjective, "accs|sing|masc|anim"),
            reading(Adjective, "accs|sing|masc"),
        ];
        let noun = [reading(Noun, "accs|sing|masc|inan")];
        let proof = check(AdjectiveNoun, &modifier, &noun, Incompatible);
        assert_eq!(proof.conflicts.len(), 1);
        assert_eq!(proof.conflicts[0].feature, F::Animacy);
        assert_eq!(proof.conflicts[0].left, "Animate");
        assert_eq!(proof.conflicts[0].right, "Inanimate");
        check(AdjectiveNoun, &modifier[1..], &noun, Unknown);
        check(
            AdjectiveNoun,
            &[reading(Adjective, "accs|sing|femn")],
            &[reading(Noun, "accs|sing|femn|inan")],
            Compatible,
        );
    }

    #[test]
    fn role_ambiguity_cannot_be_outvoted_by_agreement() {
        let noun = [
            reading(Noun, "nomn|sing|masc"),
            reading(Verb, "past|sing|masc"),
        ];
        let predicate = [reading(Verb, "past|sing|femn")];
        check(SubjectPredicate, &noun, &predicate, Unknown);
        let evidence = agreement_reading_support(SubjectPredicate, &noun, &predicate);
        assert!(evidence.role_ambiguous);
        assert_eq!(evidence.conflicting_pairs, 0);
        check(SubjectPredicate, &[], &predicate, Unknown);
    }
}
