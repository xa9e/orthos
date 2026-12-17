pub fn feature_unification_agreement_check(
    relation: AgreementRelationKind,
    left_analyses: &[MorphAnalysis],
    right_analyses: &[MorphAnalysis],
) -> AgreementCheck {
    let unification = unify_reading_pairs(relation, left_analyses, right_analyses);
    let compatibility = unification.compatibility();
    AgreementCheck {
        relation,
        compatibility,
        conflicts: unification.conflicts(),
        unknown_features: unification.unknown_features(),
        unification: Some(unification),
    }
}

pub fn adjective_noun_feature_unification(
    modifiers: &[MorphAnalysis],
    nouns: &[MorphAnalysis],
) -> FeatureUnification {
    unify_reading_pairs(AgreementRelationKind::AdjectiveNoun, modifiers, nouns)
}

pub fn relative_pronoun_antecedent_feature_unification(
    antecedents: &[MorphAnalysis],
    relatives: &[MorphAnalysis],
) -> FeatureUnification {
    unify_reading_pairs(
        AgreementRelationKind::RelativePronounAntecedent,
        antecedents,
        relatives,
    )
}

pub fn subject_predicate_feature_unification(
    subjects: &[MorphAnalysis],
    predicates: &[MorphAnalysis],
) -> FeatureUnification {
    unify_reading_pairs(
        AgreementRelationKind::SubjectPredicate,
        subjects,
        predicates,
    )
}

fn unify_reading_pairs(
    relation: AgreementRelationKind,
    left: &[MorphAnalysis],
    right: &[MorphAnalysis],
) -> FeatureUnification {
    let mut proof = ReadingProof::default();
    let support = evaluate_agreement_readings(relation, left, right, |verdict, pair| {
        proof.record(verdict, pair);
    });
    let unification = proof.render(relation, support);
    debug_assert_eq!(unification.compatibility(), support.compatibility);
    unification
}

/// Explain only the strongest surviving tier: a real witness beats an
/// incomplete one, and either beats refuted alternatives. Keep the two sides
/// of each comparison together, even if the same feature occurs more than
/// once. The set is bounded by the typed feature domains, not token ambiguity.
#[derive(Default)]
struct ReadingProof {
    verdict: Option<MorphCompatibility>,
    comparisons: [BTreeSet<ReadingConstraint>; 5],
    universal_conflict: [bool; 5],
}

impl ReadingProof {
    fn record(&mut self, verdict: MorphCompatibility, pair: ReadingPair) {
        use MorphCompatibility::*;
        match (self.verdict, verdict) {
            (Some(old), new) if old == new => {}
            (Some(Compatible), _) | (Some(Unknown), Incompatible) => return,
            _ => {
                self.verdict = Some(verdict);
                self.comparisons.iter_mut().for_each(BTreeSet::clear);
                self.universal_conflict.fill(true);
            }
        }
        for (slot, constraint) in pair.0.into_iter().enumerate() {
            self.universal_conflict[slot] &=
                constraint.is_some_and(|c| c.compatibility() == Incompatible);
            if let Some(c) = constraint {
                self.comparisons[slot].insert(c);
            }
        }
    }

    fn render(
        self,
        relation: AgreementRelationKind,
        support: AgreementReadingSupport,
    ) -> FeatureUnification {
        use AgreementRelationKind::*;
        use MorphCompatibility::*;
        let mut proof = FeatureUnification::new(relation);
        if self.verdict.is_none() {
            let feature = if relation == AdjectiveNoun {
                AgreementFeatureKind::Case
            } else {
                AgreementFeatureKind::Number
            };
            let note = if support.role_ambiguous {
                "role ambiguity outside agreement relation"
            } else {
                "missing role-eligible reading pair"
            };
            return proof.with_step(unknown_step(feature, note));
        }

        // Prefer dimensions contradicted by every reading. If no dimension
        // alone refutes all pairs, retain the actual conflicting comparisons
        // instead of fabricating an empty Case conflict.
        let universal = self.universal_conflict.contains(&true);
        for (slot, comparisons) in self.comparisons.into_iter().enumerate() {
            if slot == 3 && comparisons.is_empty() {
                proof.steps.push(not_applicable_step(
                    AgreementFeatureKind::Gender,
                    "no selected reading pair requires gender agreement",
                ));
            }
            for comparison in comparisons {
                let conflict = comparison.compatibility() == Incompatible;
                if support.compatibility == Incompatible
                    && if universal {
                        conflict != self.universal_conflict[slot]
                    } else {
                        !conflict
                    }
                {
                    continue;
                }
                let mut step = comparison.step();
                if conflict && !universal {
                    step.note =
                        Some("one of the conflicts refuting all whole-reading pairs".to_owned());
                }
                proof.steps.push(step);
            }
        }
        proof
    }
}
