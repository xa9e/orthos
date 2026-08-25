#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntroductoryConstructionDebugEntry {
    pub id: usize,
    pub kind: String,
    pub canonical: String,
    pub span: Span,
    pub comma_span: Option<Span>,
    pub separator_gap: Span,
    pub continuation_token: Option<usize>,
    pub confidence: String,
    pub blockers: Vec<String>,
    pub actionable: bool,
    pub requires_closing_comma: bool,
}

impl IntroductoryConstructionDebugEntry {
    fn from_construction(construction: &crate::syntax::IntroductoryConstruction<'_>) -> Self {
        Self {
            id: construction.id,
            kind: format!("{:?}", construction.kind),
            canonical: construction.canonical.clone(),
            span: construction.span,
            comma_span: construction.comma_span,
            separator_gap: construction.separator_gap,
            continuation_token: construction.continuation_token.map(|index| index.get()),
            confidence: format!("{:?}", construction.confidence),
            blockers: construction
                .blockers
                .iter()
                .map(|blocker| format!("{blocker:?}"))
                .collect(),
            actionable: construction.is_actionable(),
            requires_closing_comma: construction.requires_closing_comma(),
        }
    }
}
