#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProofConfidence {
    Certain,
    Strong,
    Weak,
    Ambiguous,
}

impl From<SyntaxConfidence> for ProofConfidence {
    fn from(value: SyntaxConfidence) -> Self {
        match value {
            SyntaxConfidence::Certain => Self::Certain,
            SyntaxConfidence::Strong => Self::Strong,
            SyntaxConfidence::Weak => Self::Weak,
            SyntaxConfidence::Ambiguous => Self::Ambiguous,
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SuppressionReason {
    InlineSuppression,
    FileSuppression,
    UnsafeBoundary,
    QuoteBoundary,
    ParenthesisBoundary,
    DirectSpeechBoundary,
    ClauseBoundary,
    SentenceBoundary,
    AmbiguousMorphology,
    UnknownMorphology,
    InsufficientMorphology,
    ConflictNotProven,
    CompetingSubjectRole,
    CompetingRecipientRole,
    CompetingAdjunctRole,
    NonActionableConfidence,
    PunctuationBetween,
    NewlineBetween,
    Coordination,
    UnsupportedRuleCapability,
    EmptySpan,
    Unknown,
}

impl From<SyntaxRelationBlocker> for SuppressionReason {
    fn from(value: SyntaxRelationBlocker) -> Self {
        match value {
            SyntaxRelationBlocker::PunctuationBetween => Self::PunctuationBetween,
            SyntaxRelationBlocker::SentenceBoundaryBetween => Self::SentenceBoundary,
            SyntaxRelationBlocker::NewlineBetween => Self::NewlineBetween,
            SyntaxRelationBlocker::AmbiguousMorphology => Self::AmbiguousMorphology,
            SyntaxRelationBlocker::UnknownMorphology => Self::UnknownMorphology,
            SyntaxRelationBlocker::Coordination => Self::Coordination,
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticProofKind {
    AgreementConflict,
    GovernmentConflict,
    QuantityConflict,
    PunctuationConflict,
    TypographyConflict,
    LexicalConflict,
    BoundarySuppression,
    IslandSuppression,
    AmbiguitySuppression,
    CapabilityContract,
    DocumentConsistency,
    DocumentAbbreviation,
    Unknown,
}

#[derive(Debug, Clone, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct DiagnosticFact {
    pub key: String,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<Span>,
}

impl DiagnosticFact {
    pub fn new(key: impl Into<String>, value: impl Into<String>, span: Option<Span>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            span,
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct DiagnosticAssumption {
    pub key: String,
    pub value: String,
    pub confidence: ProofConfidence,
}

impl DiagnosticAssumption {
    pub fn new(key: impl Into<String>, value: impl Into<String>, confidence: ProofConfidence) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            confidence,
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct DiagnosticConflict {
    pub kind: String,
    pub expected: Vec<String>,
    pub observed: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct SuppressedAlternative {
    pub label: String,
    pub reason: SuppressionReason,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<Span>,
}

/// Internal evidence that a [`DiagnosticProof`] passed the actionable-fix contract.
///
/// The capability stays crate-private: external callers may inspect
/// [`DiagnosticProof::is_actionable`], but possession of fix authority is an
/// implementation detail of the checker/fix pipeline.
#[derive(Debug, Copy, Clone)]
#[must_use = "an actionable proof is a capability for a verified operation"]
pub(crate) struct ActionableDiagnosticProof {
    kind: DiagnosticProofKind,
}

impl ActionableDiagnosticProof {
    pub(crate) fn kind(self) -> DiagnosticProofKind {
        self.kind
    }
}

/// Captured local source for a suggestion requiring explicit user review.
/// This capability is deliberately not reconstructed from serialized facts.
#[derive(Debug, Clone, Eq, PartialEq)]
struct ReviewScope {
    span: Span,
    source: String,
    adjacent: [Option<char>; 4],
    priority: ReviewPriority,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum ReviewPriority {
    Contextual,
    Fallback,
}

impl ReviewScope {
    // A token left unchanged can become part of @name, a longer word or
    // a dotted file name during typing. Include the dot and its neighbour,
    // preserving start/end of input, without copying the entire document.
    fn adjacent(text: &str, span: Span) -> [Option<char>; 4] {
        let mut before = text[..span.start].chars().rev();
        let mut after = text[span.end..].chars();
        [before.next(), before.next(), after.next(), after.next()]
    }

    fn matches(&self, text: &str) -> bool {
        text.get(self.span.start..self.span.end) == Some(self.source.as_str())
            && Self::adjacent(text, self.span) == self.adjacent
    }
}

/// Runtime diagnostic evidence produced by Orthos analysis.
///
/// External callers can inspect proof data through read-only accessors, but
/// cannot construct or deserialize a trusted proof and therefore cannot mint
/// auto-fix authority.
///
/// ```compile_fail
/// use orthos::{DiagnosticProof, DiagnosticProofKind, SyntaxConfidence};
///
/// let _forged = DiagnosticProof::new(
///     DiagnosticProofKind::GovernmentConflict,
///     SyntaxConfidence::Strong,
/// );
/// ```
#[derive(Debug, Clone, Eq, PartialEq, serde::Serialize)]
pub struct DiagnosticProof {
    kind: DiagnosticProofKind,
    facts: Vec<DiagnosticFact>,
    assumptions: Vec<DiagnosticAssumption>,
    #[serde(skip_serializing_if = "Option::is_none")]
    conflict: Option<DiagnosticConflict>,
    confidence: ProofConfidence,
    blockers: Vec<SuppressionReason>,
    suppressed_alternatives: Vec<SuppressedAlternative>,
    #[serde(skip)]
    review_scope: Option<Box<ReviewScope>>,
}

impl DiagnosticProof {
    pub(crate) fn new(kind: DiagnosticProofKind, confidence: SyntaxConfidence) -> Self {
        Self {
            kind,
            facts: Vec::new(),
            assumptions: Vec::new(),
            conflict: None,
            confidence: confidence.into(),
            blockers: Vec::new(),
            suppressed_alternatives: Vec::new(),
            review_scope: None,
        }
    }

    pub(crate) const REVIEW_MODAL_PREDICATE: &str = "modal_predicate_form";

    /// A contextual correction can be well supported without being safe to
    /// apply in bulk. Keep that distinction even on a normally trusted rule.
    pub(crate) fn for_editor_review(self, span: Span, text: &str) -> Self {
        self.with_review_scope(span, text, ReviewPriority::Contextual)
    }

    /// A speculative spelling edit must also yield to corrections supplied
    /// by a more specific rule on any overlapping part of the input.
    pub(crate) fn for_fallback_review(self, span: Span, text: &str) -> Self {
        self.with_review_scope(span, text, ReviewPriority::Fallback)
    }

    pub(crate) fn is_fallback_review(&self) -> bool {
        self.review_scope.as_ref().is_some_and(|scope| scope.priority == ReviewPriority::Fallback)
    }

    fn with_review_scope(mut self, span: Span, text: &str, priority: ReviewPriority) -> Self {
        self.review_scope = Some(Box::new(ReviewScope {
            span,
            source: text[span.start..span.end].to_owned(),
            adjacent: ReviewScope::adjacent(text, span),
            priority,
        }));
        self.with_fact(DiagnosticFact::new("edit_policy", "review_only", Some(span)))
    }

    pub fn is_review_only(&self) -> bool {
        self.review_scope.is_some()
    }

    pub(crate) const REVIEW_DATIVE_FORM: &str = "preposition_dative_form";

    pub(crate) const REVIEW_VALENCY_FORM: &str = "valency_complement_form";

    /// Require one exact replacement, still bound to the checked source.
    /// Ordinary government proofs compare case labels on a whole phrase,
    /// not a single reviewed noun form, and remain ineligible here.
    pub(crate) fn matches_editor_review(&self, text: &str, span: Span, replacement: &str) -> bool {
        let (Some(scope), Some(conflict)) = (&self.review_scope, &self.conflict) else {
            return false;
        };
        let ([observed], [expected]) = (&conflict.observed[..], &conflict.expected[..]) else {
            return false;
        };
        let modal_predicate = self.kind == DiagnosticProofKind::AgreementConflict
            && conflict.kind == Self::REVIEW_MODAL_PREDICATE
            && scope.span.start < span.start
            && scope.span.end == span.end;
        let supported = modal_predicate || self.kind == DiagnosticProofKind::LexicalConflict
            || (self.kind == DiagnosticProofKind::GovernmentConflict
                && matches!(conflict.kind.as_str(), Self::REVIEW_DATIVE_FORM | Self::REVIEW_VALENCY_FORM)
                && scope.span.start < span.start
                && scope.span.end == span.end);
        // A relative has evidence on both sides (antecedent and predicate).
        // Ordinary case/government proofs do not authorize this operation.
        let supported = supported || (self.kind == DiagnosticProofKind::GovernmentConflict
            && conflict.kind == Self::REVIEW_RELATIVE_FORM
            && scope.span.start < span.start
            && scope.span.end > span.end);
        supported && self.strong_unblocked()
            && scope.span.start <= span.start
            && span.start < span.end
            && span.end <= scope.span.end
            && scope.matches(text)
            && conflict.span == span
            && text.get(span.start..span.end) == Some(observed.as_str())
            && !replacement.is_empty()
            && expected == replacement
    }

    pub(crate) const REVIEW_RELATIVE_FORM: &str = "relative_pronoun_form";

    pub(crate) fn lexical_choices(&self, text: &str, span: Span) -> &[String] {
        let (Some(scope), Some(conflict)) = (&self.review_scope, &self.conflict) else {
            return &[];
        };
        let [a, b] = conflict.expected.as_slice() else {
            return &[];
        };
        if self.kind == DiagnosticProofKind::LexicalConflict
            && conflict.kind == "keyboard_neighbor_choices"
            && scope.priority == ReviewPriority::Fallback
            && self.strong_unblocked()
            && scope.span == span
            && conflict.span == span
            && scope.matches(text)
            && conflict.observed.len() == 1
            && text.get(span.start..span.end) == Some(conflict.observed[0].as_str())
            && !a.is_empty()
            && !b.is_empty()
            && a != b
            && a != &conflict.observed[0]
            && b != &conflict.observed[0]
        {
            &conflict.expected
        } else {
            &[]
        }
    }

    pub(crate) fn with_fact(mut self, fact: DiagnosticFact) -> Self {
        self.facts.push(fact);
        self
    }

    pub(crate) fn with_conflict(mut self, conflict: DiagnosticConflict) -> Self {
        self.conflict = Some(conflict);
        self
    }

    pub(crate) fn with_blockers(mut self, blockers: impl IntoIterator<Item = SuppressionReason>) -> Self {
        self.blockers.extend(blockers);
        self.blockers.sort_unstable();
        self.blockers.dedup();
        self
    }

    pub(crate) fn with_suppressed_alternative(mut self, alternative: SuppressedAlternative) -> Self {
        self.suppressed_alternatives.push(alternative);
        self
    }

    pub fn kind(&self) -> DiagnosticProofKind {
        self.kind
    }

    pub fn facts(&self) -> &[DiagnosticFact] {
        &self.facts
    }

    pub fn assumptions(&self) -> &[DiagnosticAssumption] {
        &self.assumptions
    }

    pub fn conflict(&self) -> Option<&DiagnosticConflict> {
        self.conflict.as_ref()
    }

    pub fn confidence(&self) -> ProofConfidence {
        self.confidence
    }

    pub fn blockers(&self) -> &[SuppressionReason] {
        &self.blockers
    }

    pub fn suppressed_alternatives(&self) -> &[SuppressedAlternative] {
        &self.suppressed_alternatives
    }

    fn strong_unblocked(&self) -> bool {
        matches!(self.confidence, ProofConfidence::Certain | ProofConfidence::Strong)
            && self.blockers.is_empty()
    }

    /// Validate the runtime proof once and return a stronger capability type.
    pub(crate) fn actionable(&self) -> Option<ActionableDiagnosticProof> {
        if self.is_review_only() || !self.strong_unblocked() {
            return None;
        }
        self.conflict.as_ref()?;
        Some(ActionableDiagnosticProof { kind: self.kind })
    }

    pub fn is_actionable(&self) -> bool {
        self.actionable().is_some()
    }
}
