#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrepositionalScopeDebugEntry {
    pub id: usize,
    pub preposition: String,
    pub head: String,
    pub modifiers: Vec<String>,
    pub span: Span,
    pub governed_cases: Vec<String>,
    pub confidence: String,
    pub blockers: Vec<String>,
    pub actionable: bool,
}

impl PrepositionalScopeDebugEntry {
    fn from_scope(scope: &crate::syntax::PrepositionalScopeGroup<'_>) -> Self {
        Self {
            id: scope.id,
            preposition: scope.preposition.text.to_owned(),
            head: scope.head().text.to_owned(),
            modifiers: scope
                .nominal_group
                .modifiers()
                .iter()
                .map(|modifier| modifier.structural().token.text.to_owned())
                .collect(),
            span: scope.span,
            governed_cases: scope
                .governed_cases
                .iter()
                .map(|case| format!("{case:?}"))
                .collect(),
            confidence: format!("{:?}", scope.confidence),
            blockers: scope
                .blockers
                .iter()
                .map(|blocker| format!("{blocker:?}"))
                .collect(),
            actionable: scope.is_actionable(),
        }
    }
}
