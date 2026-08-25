#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoordinationSeriesDebugEntry {
    pub id: usize,
    pub kind: String,
    pub role: String,
    pub group_id: usize,
    pub conjunction: String,
    pub leading_conjunction: String,
    pub context_kind: Option<String>,
    pub context_head: Option<String>,
    pub governed_case: Option<String>,
    pub members: Vec<String>,
    pub connector_count: usize,
    pub missing_comma_gaps: Vec<Span>,
    pub existing_comma_spans: Vec<Span>,
    pub confidence: String,
    pub blockers: Vec<String>,
    pub actionable: bool,
    pub requires_comma: bool,
}

impl CoordinationSeriesDebugEntry {
    fn from_series(series: &crate::syntax::CoordinationSeries<'_>) -> Self {
        Self {
            id: series.id,
            kind: format!("{:?}", series.kind),
            role: format!("{:?}", series.role),
            group_id: series.group_id,
            conjunction: series.conjunction.clone(),
            leading_conjunction: series.leading_conjunction.text.to_owned(),
            context_kind: series.context_kind.map(|kind| format!("{kind:?}")),
            context_head: series
                .context_head
                .as_ref()
                .map(|head| head.token.text.to_owned()),
            governed_case: series.governed_case.map(|case| format!("{case:?}")),
            members: series
                .members
                .iter()
                .map(|member| member.token.text.to_owned())
                .collect(),
            connector_count: series.connectors.len(),
            missing_comma_gaps: series.missing_comma_gaps.clone(),
            existing_comma_spans: series.existing_comma_spans.clone(),
            confidence: format!("{:?}", series.confidence),
            blockers: series
                .blockers
                .iter()
                .map(|blocker| format!("{blocker:?}"))
                .collect(),
            actionable: series.is_actionable(),
            requires_comma: series.requires_comma(),
        }
    }
}
