#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum PrepositionalScopeBlocker {
    UnresolvedNominalRoles,
    MissingGovernmentRelation,
    GovernmentConflict,
    MissingModifierAgreement,
    ModifierAgreementConflict,
    CrossIsland,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PrepositionalScopeGroup<'a> {
    pub id: usize,
    pub preposition_token: crate::analysis::TokenIndex,
    pub preposition: Token<'a>,
    pub nominal_group: ResolvedNominalGroupCandidate<'a>,
    pub span: Span,
    pub governed_cases: Vec<crate::morph::Case>,
    pub confidence: SyntaxConfidence,
    pub blockers: Vec<PrepositionalScopeBlocker>,
}

impl<'a> PrepositionalScopeGroup<'a> {
    pub fn is_actionable(&self) -> bool {
        self.confidence.is_actionable() && self.blockers.is_empty()
    }

    pub fn head_token(&self) -> crate::analysis::TokenIndex {
        self.nominal_group.head().structural().token_index
    }

    pub fn head(&self) -> &Token<'a> {
        &self.nominal_group.head().structural().token
    }

    pub fn modifier_count(&self) -> usize {
        self.nominal_group.modifiers().len()
    }
}
