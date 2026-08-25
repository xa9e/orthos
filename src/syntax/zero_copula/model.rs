#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ZeroCopulaNominalEvidence {
    InanimateProperSubjectCommonNominativePredicate,
    DemonstrativePronounSubjectCommonNominativePredicate,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ZeroCopulaClauseStart {
    SentenceInitial,
    AfterSubordinator,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ZeroCopulaSeparatorKind {
    MissingDash,
    Dash,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ZeroCopulaDashPolicy {
    Required,
    NotRequired,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ZeroCopulaNominalBlocker {
    CrossIsland,
    AdditionalPredicate,
    ComplexCoordination,
    UnsupportedLongTail,
    UnsafeSeparator,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ZeroCopulaNominalCore<'a> {
    pub id: usize,
    pub island_id: usize,
    pub subject: ClauseTerm<'a>,
    pub predicate: ClauseTerm<'a>,
    pub evidence: ZeroCopulaNominalEvidence,
    pub clause_start: ZeroCopulaClauseStart,
    pub separator_kind: ZeroCopulaSeparatorKind,
    pub dash_policy: ZeroCopulaDashPolicy,
    pub separator_span: Span,
    pub span: Span,
    pub confidence: SyntaxConfidence,
    pub blockers: Vec<ZeroCopulaNominalBlocker>,
}

impl<'a> ZeroCopulaNominalCore<'a> {
    pub fn is_actionable(&self) -> bool {
        self.confidence.is_actionable() && self.blockers.is_empty()
    }

    pub fn requires_dash(&self) -> bool {
        self.is_actionable()
            && self.dash_policy == ZeroCopulaDashPolicy::Required
            && self.separator_kind == ZeroCopulaSeparatorKind::MissingDash
    }

    pub fn to_predicate_core(&self, id: usize) -> PredicateCore<'a> {
        PredicateCore {
            id,
            island_id: self.island_id,
            predicate: self.predicate.clone(),
            predicate_kind: ClausePredicateKind::Nominal,
            source: PredicateCoreSource::ZeroCopulaNominal,
            normalized_surface: None,
            confidence: self.confidence,
        }
    }
}
