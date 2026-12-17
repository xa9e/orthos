/// A nominal attachment always has the lexical head carried by its edge.
/// The document index holds additional interpretations, never replacement
/// tokens or fabricated plural dictionary readings.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum NominalReferenceKind {
    Lexical,
    Additive,
    Disjunctive,
    UnresolvedCoordination,
    SharedHead,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NominalReferenceCandidate {
    /// Rightmost nominal token, shared with the lexical attachment.
    pub head: crate::analysis::TokenIndex,
    pub kind: NominalReferenceKind,
    /// Coordinated nominals, or the contrasting modifiers for an elided head.
    pub members: Vec<crate::analysis::TokenIndex>,
    pub connectors: Vec<crate::analysis::TokenIndex>,
    /// Actual readings licensing this interpretation of the overt noun.
    pub head_readings: Vec<crate::morph::MorphAnalysis>,
    pub shared_cases: Vec<crate::morph::Case>,
}

/// Sparse immutable index, ordered by token so lookup does not scan the
/// document and traversals never depend on hash-table iteration order.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct NominalReferenceIndex {
    candidates: Vec<NominalReferenceCandidate>,
}

impl NominalReferenceIndex {
    fn from_candidates(mut candidates: Vec<NominalReferenceCandidate>) -> Self {
        for candidate in &mut candidates {
            candidate.shared_cases.sort_unstable();
            candidate.shared_cases.dedup();
        }
        candidates.sort_by(|a, b| {
            (a.head, a.kind, &a.members, &a.connectors).cmp(&(
                b.head,
                b.kind,
                &b.members,
                &b.connectors,
            ))
        });
        candidates.dedup();
        Self { candidates }
    }

    pub fn for_head(&self, head: crate::analysis::TokenIndex) -> &[NominalReferenceCandidate] {
        let start = self.candidates.partition_point(|c| c.head < head);
        let rest = &self.candidates[start..];
        &rest[..rest.partition_point(|c| c.head == head)]
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = &NominalReferenceCandidate> {
        self.candidates.iter()
    }
}

impl AgreementGraphEdgeKind {
    pub fn is_nominal_attachment(self) -> bool {
        matches!(
            self,
            Self::RelativePronounAntecedent | Self::PostpositiveParticipleHead
        )
    }
}

/// Syntax-level policy. Permission to try a repair is not proof that a
/// unique inflected surface exists; normal replacement checks still apply.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum NominalAttachmentDecision {
    Accept,
    Abstain,
    ReportOnly,
    ReportAndRepair,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum NominalAttachmentReason {
    CompatibleReading,
    CompatiblePersonalGender,
    CompatibleGroup,
    AmbiguousGroup,
    IncompleteEvidence,
    BlockedEdge,
    UnsupportedEdge,
    AmbiguousTarget,
    UnanimousConflict,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct NominalAttachmentEvidence {
    pub decision: NominalAttachmentDecision,
    pub reason: NominalAttachmentReason,
    /// Interpretation decisive for the verdict, or the default lexical one.
    pub source: NominalReferenceKind,
    /// Number of indexed alternatives at the head, excluding the edge itself.
    pub alternatives: usize,
}

impl NominalReferenceIndex {
    /// Does a non-lexical reference license plural number at this head?
    /// This is for relative *case* repair; it does not check participle case
    /// and does not supersede the ordinary lexical number alternatives.
    pub fn plural_support(
        &self,
        head: crate::analysis::TokenIndex,
        readings: &[crate::morph::MorphAnalysis],
    ) -> crate::morph::MorphCompatibility {
        use crate::morph::MorphCompatibility::{Compatible, Incompatible, Unknown};
        let mut support = Incompatible;
        for candidate in self.for_head(head) {
            if !candidate
                .head_readings
                .iter()
                .any(|noun| readings.contains(noun))
            {
                continue;
            }
            match candidate.kind {
                NominalReferenceKind::Additive | NominalReferenceKind::SharedHead => {
                    return Compatible;
                }
                NominalReferenceKind::Disjunctive
                | NominalReferenceKind::UnresolvedCoordination => support = Unknown,
                NominalReferenceKind::Lexical => {}
            }
        }
        support
    }
}

impl NominalAttachmentEvidence {
    /// Preserve the local conflict in the ledger, but never label it as an
    /// emitted candidate when another attachment has vetoed that conclusion.
    pub(crate) fn annotate_proof(self, proof: DiagnosticProof, span: Span) -> DiagnosticProof {
        use NominalAttachmentDecision::{Abstain, Accept, ReportAndRepair, ReportOnly};
        let label = match self.decision {
            Accept => "accepted",
            Abstain => "abstained",
            ReportOnly => "report_only",
            ReportAndRepair => return proof,
        };
        let proof = proof
            .with_fact(DiagnosticFact::new("nominal_attachment", label, Some(span)))
            .with_fact(DiagnosticFact::new(
                "nominal_reference",
                format!("{:?}", self.source),
                Some(span),
            ));
        if self.decision == ReportOnly {
            return proof;
        }
        let blocker = match self.source {
            NominalReferenceKind::Lexical => SuppressionReason::ConflictNotProven,
            _ => SuppressionReason::Coordination,
        };
        proof.with_blockers([blocker])
    }
}
