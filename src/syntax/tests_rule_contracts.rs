#[cfg(test)]
mod rule_contract_tests {
    use super::*;
    use crate::corpus::Detector;

    fn signals(detector: Detector) -> BTreeSet<ProofSignalKind> {
        proof_signals_for_detector(&detector)
    }

    #[test]
    fn clause_coordination_detectors_expose_typed_proof_signals() {
        let compound = signals(Detector::CompoundSentenceCommaBasic {
            conjunctions: vec!["и".to_owned()],
            message: String::new(),
        });
        assert!(compound.contains(&ProofSignalKind::ClauseCoordination));
        assert!(!compound.contains(&ProofSignalKind::SurfaceMatch));

        let common = signals(Detector::CommonElementCompoundComma {
            conjunctions: vec!["и".to_owned()],
            message: String::new(),
        });
        assert!(common.contains(&ProofSignalKind::ClauseCoordination));
        assert!(common.contains(&ProofSignalKind::CommonElementScope));
    }

    #[test]
    fn dependency_and_junction_detectors_expose_graph_proofs() {
        let subordinate = signals(Detector::MissingCommaBeforeSubordinator {
            markers: vec!["что".to_owned()],
            message: String::new(),
        });
        assert!(subordinate.contains(&ProofSignalKind::ClauseDependency));

        let junction = signals(Detector::ConjunctionJunctionCommaGraph {
            message: String::new(),
        });
        assert!(junction.contains(&ProofSignalKind::ClauseDependency));
        assert!(junction.contains(&ProofSignalKind::ClauseJunction));
    }

    #[test]
    fn repeated_coordination_uses_series_proof_not_surface_match() {
        let series = signals(Detector::RepeatedCoordinationComma {
            conjunctions: vec!["и".to_owned()],
            message: String::new(),
        });
        assert_eq!(series, BTreeSet::from([ProofSignalKind::CoordinationSeries]));
    }

    #[test]
    fn nominal_dash_exposes_zero_copula_typed_proof() {
        let signals = signals(Detector::InanimateProperNominalDashBasic {
            message: String::new(),
        });
        assert_eq!(
            signals,
            BTreeSet::from([ProofSignalKind::ZeroCopulaNominalClause])
        );
    }

    #[test]
    fn introductory_and_relative_detectors_expose_structural_sources() {
        let introductory = signals(Detector::IntroductoryPhraseComma {
            phrases: vec!["как правило".to_owned()],
            message: String::new(),
        });
        assert!(introductory.contains(&ProofSignalKind::IntroductoryConstruction));

        let relative = signals(Detector::RelativePronounAntecedentAgreementBasic {
            message: String::new(),
        });
        assert!(relative.contains(&ProofSignalKind::RelativeClauseRelation));
        assert!(relative.contains(&ProofSignalKind::AgreementConflict));
    }

    #[test]
    fn typed_syntax_signals_select_actionable_proof_confidence_policy() {
        let requires = BTreeSet::from([
            crate::corpus::Capability::Tokenization,
            crate::corpus::Capability::Morphology,
            crate::corpus::Capability::Syntax,
        ]);
        let produces = BTreeSet::from([ProofSignalKind::ClauseCoordination]);
        assert_eq!(
            confidence_policy_for(&requires, &produces),
            ConfidencePolicy::EmitWhenTypedSyntaxProofIsActionable
        );
    }

}
