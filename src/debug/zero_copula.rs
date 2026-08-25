#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZeroCopulaNominalDebugEntry {
    pub id: usize,
    pub island_id: usize,
    pub subject: String,
    pub predicate: String,
    pub evidence: String,
    pub clause_start: String,
    pub separator_kind: String,
    pub dash_policy: String,
    pub separator_span: Span,
    pub span: Span,
    pub confidence: String,
    pub blockers: Vec<String>,
    pub actionable: bool,
    pub requires_dash: bool,
}

impl ZeroCopulaNominalDebugEntry {
    fn from_core(core: &crate::syntax::ZeroCopulaNominalCore<'_>) -> Self {
        Self {
            id: core.id,
            island_id: core.island_id,
            subject: core.subject.token.text.to_owned(),
            predicate: core.predicate.token.text.to_owned(),
            evidence: format!("{:?}", core.evidence),
            clause_start: format!("{:?}", core.clause_start),
            separator_kind: format!("{:?}", core.separator_kind),
            dash_policy: format!("{:?}", core.dash_policy),
            separator_span: core.separator_span,
            span: core.span,
            confidence: format!("{:?}", core.confidence),
            blockers: core
                .blockers
                .iter()
                .map(|blocker| format!("{blocker:?}"))
                .collect(),
            actionable: core.is_actionable(),
            requires_dash: core.requires_dash(),
        }
    }
}
