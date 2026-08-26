#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ProofSignalKind {
    AgreementConflict,
    GovernmentConflict,
    QuantityConflict,
    BoundarySuppression,
    ClauseDependency,
    ClauseJunction,
    ClauseCoordination,
    CoordinationGroup,
    CoordinationSeries,
    CommonElementScope,
    IntroductoryConstruction,
    RelativeClauseRelation,
    ZeroCopulaNominalClause,
    AmbiguitySuppression,
    DocumentConsistency,
    DocumentAbbreviation,
    DiagnosticLedger,
    SurfaceMatch,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ConfidencePolicy {
    EmitOnlyWhenAllAnalysesConflict,
    EmitWhenSingleSafeAnalysisConflicts,
    EmitWhenTypedSyntaxProofIsActionable,
    SurfaceDeterministic,
    InformationalOnly,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RuleCapabilityContract {
    pub requires: BTreeSet<crate::corpus::Capability>,
    pub produces: BTreeSet<ProofSignalKind>,
    pub confidence_policy: ConfidencePolicy,
}

impl RuleCapabilityContract {
    pub fn from_rule(rule: &crate::corpus::Rule) -> Self {
        let requires = rule.requires.iter().copied().collect::<BTreeSet<_>>();
        let produces = proof_signals_for_detector(&rule.detector);
        let confidence_policy = confidence_policy_for(&requires, &produces);
        Self {
            requires,
            produces,
            confidence_policy,
        }
    }

    pub fn requires(&self, capability: crate::corpus::Capability) -> bool {
        self.requires.contains(&capability)
    }

    pub fn produces(&self, signal: ProofSignalKind) -> bool {
        self.produces.contains(&signal)
    }
}

fn confidence_policy_for(
    requires: &BTreeSet<crate::corpus::Capability>,
    produces: &BTreeSet<ProofSignalKind>,
) -> ConfidencePolicy {
    if produces.iter().copied().any(is_typed_syntax_signal) {
        ConfidencePolicy::EmitWhenTypedSyntaxProofIsActionable
    } else if requires.contains(&crate::corpus::Capability::Morphology) {
        ConfidencePolicy::EmitOnlyWhenAllAnalysesConflict
    } else if requires.contains(&crate::corpus::Capability::Regex) {
        ConfidencePolicy::SurfaceDeterministic
    } else {
        ConfidencePolicy::InformationalOnly
    }
}

fn proof_signals_for_detector(detector: &crate::corpus::Detector) -> BTreeSet<ProofSignalKind> {
    let mut out = BTreeSet::new();
    match detector {
        crate::corpus::Detector::AdjNounAgreementDemo { .. }
        | crate::corpus::Detector::NominalGroupModifierAgreementBasic { .. }
        | crate::corpus::Detector::NominalModifierAgreementExpanded { .. }
        | crate::corpus::Detector::SubjectPredicateAgreementBasic { .. }
        | crate::corpus::Detector::CoordinatedSubjectPredicateAgreementPrecise { .. }
        | crate::corpus::Detector::ObaObeGenderAgreementBasic { .. } => {
            out.insert(ProofSignalKind::AgreementConflict);
        }
        crate::corpus::Detector::PrepositionGovernmentBasic { .. }
        | crate::corpus::Detector::PrepositionNominalGroupGovernmentBasic { .. }
        | crate::corpus::Detector::VerbGovernmentBasic { .. } => {
            out.insert(ProofSignalKind::GovernmentConflict);
        }
        crate::corpus::Detector::NumeralNounAgreementBasic { .. }
        | crate::corpus::Detector::NumeralGovernmentExpanded { .. }
        | crate::corpus::Detector::NumeralNominalGroupAgreementBasic { .. }
        | crate::corpus::Detector::CompoundNumeralNominalGroupAgreementBasic { .. }
        | crate::corpus::Detector::TypedCompoundNumeralNominalGroupAgreementBasic { .. }
        | crate::corpus::Detector::CompoundNumeralNominalAgreementExpanded { .. }
        | crate::corpus::Detector::PoltoraAgreementBasic { .. }
        | crate::corpus::Detector::CollectiveFeminineNounBasic { .. } => {
            out.insert(ProofSignalKind::QuantityConflict);
        }
        crate::corpus::Detector::MissingCommaBeforeSubordinator { .. }
        | crate::corpus::Detector::InitialSubordinateInstructionCommaBasic { .. } => {
            out.insert(ProofSignalKind::ClauseDependency);
            out.insert(ProofSignalKind::BoundarySuppression);
        }
        crate::corpus::Detector::IntroductoryPhraseComma { .. }
        | crate::corpus::Detector::IntroductoryParentheticalPunctuation { .. } => {
            out.insert(ProofSignalKind::IntroductoryConstruction);
            out.insert(ProofSignalKind::BoundarySuppression);
        }
        crate::corpus::Detector::CoordinationCommaBasic { .. }
        | crate::corpus::Detector::PhraseologicalCoordinationComma { .. } => {
            out.insert(ProofSignalKind::CoordinationGroup);
            out.insert(ProofSignalKind::BoundarySuppression);
        }
        crate::corpus::Detector::RepeatedCoordinationComma { .. } => {
            out.insert(ProofSignalKind::CoordinationSeries);
        }
        crate::corpus::Detector::CompoundSentenceCommaBasic { .. } => {
            out.insert(ProofSignalKind::ClauseCoordination);
        }
        crate::corpus::Detector::CommonElementCompoundComma { .. } => {
            out.insert(ProofSignalKind::ClauseCoordination);
            out.insert(ProofSignalKind::CommonElementScope);
        }
        crate::corpus::Detector::HomogeneousSubordinateCoordinationComma { .. } => {
            out.insert(ProofSignalKind::ClauseDependency);
        }
        crate::corpus::Detector::ConjunctionJunctionCommaGraph { .. } => {
            out.insert(ProofSignalKind::ClauseDependency);
            out.insert(ProofSignalKind::ClauseJunction);
        }
        crate::corpus::Detector::InanimateProperNominalDashBasic { .. } => {
            out.insert(ProofSignalKind::ZeroCopulaNominalClause);
        }
        crate::corpus::Detector::MissingCommaBeforeRelativeClauseBasic { .. }
        | crate::corpus::Detector::MissingCommaAfterRelativeClauseBasic { .. }
        | crate::corpus::Detector::MissingCommaBeforeRelativeClauseExpanded { .. }
        | crate::corpus::Detector::MissingCommaAfterRelativeClauseExpanded { .. }
        | crate::corpus::Detector::RelativePronounAntecedentAgreementBasic { .. }
        | crate::corpus::Detector::RelativePronounAntecedentAgreementExpanded { .. }
        | crate::corpus::Detector::RelativePronounCaseRoleBasic { .. }
        | crate::corpus::Detector::RelativePronounCaseRoleExpanded { .. } => {
            out.insert(ProofSignalKind::RelativeClauseRelation);
        }
        crate::corpus::Detector::DocumentAbbreviationExpansion { .. } => {
            out.insert(ProofSignalKind::DocumentAbbreviation);
            out.insert(ProofSignalKind::DiagnosticLedger);
        }
        crate::corpus::Detector::DocumentStyleConsistency { .. } => {
            out.insert(ProofSignalKind::DocumentConsistency);
            out.insert(ProofSignalKind::DiagnosticLedger);
        }
        _ => {
            out.insert(ProofSignalKind::SurfaceMatch);
        }
    }
    if matches!(
        detector,
        crate::corpus::Detector::RelativePronounAntecedentAgreementBasic { .. }
            | crate::corpus::Detector::RelativePronounAntecedentAgreementExpanded { .. }
    ) {
        out.insert(ProofSignalKind::AgreementConflict);
    }
    out
}

fn is_typed_syntax_signal(signal: ProofSignalKind) -> bool {
    matches!(
        signal,
        ProofSignalKind::ClauseDependency
            | ProofSignalKind::ClauseJunction
            | ProofSignalKind::ClauseCoordination
            | ProofSignalKind::CoordinationGroup
            | ProofSignalKind::CoordinationSeries
            | ProofSignalKind::CommonElementScope
            | ProofSignalKind::IntroductoryConstruction
            | ProofSignalKind::RelativeClauseRelation
            | ProofSignalKind::ZeroCopulaNominalClause
    )
}
