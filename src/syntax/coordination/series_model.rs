#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum CoordinationSeriesKind {
    RepeatedConjunction,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum CoordinationSeriesRole {
    Nominal,
    Modifier,
    Predicate,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum CoordinationSeriesContextKind {
    VerbGovernment,
    SubjectPredicate,
    ModifierHead,
    SharedSubjectPredicates,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum CoordinationSeriesBlocker {
    UnsupportedGroupKind,
    MissingLeadingConjunction,
    ConnectorMismatch,
    PhraseologicalPair,
    MissingRoleContext,
    GovernmentCaseMismatch,
    UnsupportedPredicateContext,
    MissingSharedSubjectPredicateContext,
    NonFinitePredicateMember,
    SubjectPredicateConflict,
    UnsafeSeparatorGap,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CoordinationSeries<'a> {
    pub id: usize,
    pub kind: CoordinationSeriesKind,
    pub role: CoordinationSeriesRole,
    pub group_id: usize,
    pub conjunction: String,
    pub leading_conjunction: Token<'a>,
    pub context_kind: Option<CoordinationSeriesContextKind>,
    pub context_head: Option<CoordinationHeadContext<'a>>,
    pub governed_case: Option<crate::morph::Case>,
    pub members: Vec<CoordinationMember<'a>>,
    pub connectors: Vec<CoordinationConnector<'a>>,
    pub missing_comma_gaps: Vec<Span>,
    pub existing_comma_spans: Vec<Span>,
    pub confidence: SyntaxConfidence,
    pub blockers: Vec<CoordinationSeriesBlocker>,
}

impl<'a> CoordinationSeries<'a> {
    pub fn is_actionable(&self) -> bool {
        self.confidence.is_actionable()
            && self.blockers.is_empty()
            && self.members.len() >= 2
            && !self.connectors.is_empty()
    }

    pub fn requires_comma(&self) -> bool {
        self.is_actionable() && !self.missing_comma_gaps.is_empty()
    }
}
