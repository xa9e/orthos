#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ClauseCoordinationKind {
    IndependentClauses,
    SharedSubjectPredicates,
    CommonInitialElement,
    Unresolved,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ClauseCommonElementKind {
    InitialAdverbial,
    InitialPrepositionalPhrase,
    InitialSubordinateClause,
    InitialIntroductoryConstruction,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ClauseCommonElement<'a> {
    pub kind: ClauseCommonElementKind,
    pub token_index: crate::analysis::TokenIndex,
    pub token: Token<'a>,
    pub span: Span,
    pub surface: String,
    pub analyses: Vec<crate::morph::MorphAnalysis>,
    pub source_dependency_link: Option<usize>,
    pub source_prepositional_scope: Option<usize>,
    pub source_introductory_construction: Option<usize>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ClauseCoordinationBlocker {
    CrossIsland,
    InterveningSubordinateBoundary,
    PossibleHomogeneousSubordinate,
    NonCommaSeparator,
    UnresolvedClauseRoles,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ClauseCoordinationLink<'a> {
    pub id: usize,
    pub conjunction: Token<'a>,
    pub left_predicate: ClauseTerm<'a>,
    pub right_predicate: ClauseTerm<'a>,
    pub left_subject: Option<MorphosyntacticTerm<'a>>,
    pub right_subject: Option<MorphosyntacticTerm<'a>>,
    pub shared_subject: Option<MorphosyntacticTerm<'a>>,
    pub left_subject_inherited: bool,
    pub common_element: Option<ClauseCommonElement<'a>>,
    pub comma_span: Option<Span>,
    pub separator_gap: Span,
    pub kind: ClauseCoordinationKind,
    pub confidence: SyntaxConfidence,
    pub blockers: Vec<ClauseCoordinationBlocker>,
}

impl<'a> ClauseCoordinationLink<'a> {
    pub fn is_actionable(&self) -> bool {
        self.confidence.is_actionable()
            && self.blockers.is_empty()
            && self.kind != ClauseCoordinationKind::Unresolved
    }

    pub fn requires_comma(&self) -> bool {
        self.is_actionable()
            && self.kind == ClauseCoordinationKind::IndependentClauses
            && self.comma_span.is_none()
    }

    pub fn forbids_comma_due_to_common_element(&self) -> bool {
        self.is_actionable()
            && self.kind == ClauseCoordinationKind::CommonInitialElement
            && self.comma_span.is_some()
    }
}
