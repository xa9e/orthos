/// Nonlexical alternatives, keyed by the same head token as the graph edge.
/// Keep indices rather than cloning the text and morphology of every member.
#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct NominalReferenceDebugEntry {
    pub head_token: usize,
    pub kind: String,
    pub member_count: usize,
    pub member_tokens: Vec<usize>,
    pub connector_count: usize,
    pub connector_tokens: Vec<usize>,
    pub head_reading_count: usize,
    pub shared_cases: Vec<crate::morph::Case>,
}

impl NominalReferenceDebugEntry {
    fn collect_from(store: &LinguisticFactStore<'_>, limits: DebugLimits) -> Vec<Self> {
        if limits.max_fact_items == 0 {
            return Vec::new();
        }
        let indices = |tokens: &[crate::analysis::TokenIndex]| {
            tokens
                .iter()
                .take(limits.max_tokens)
                .map(|i| i.get())
                .collect()
        };
        store
            .nominal_references()
            .iter()
            .take(limits.max_fact_items)
            .map(|candidate| Self {
                head_token: candidate.head.get(),
                kind: format!("{:?}", candidate.kind),
                member_count: candidate.members.len(),
                member_tokens: indices(&candidate.members),
                connector_count: candidate.connectors.len(),
                connector_tokens: indices(&candidate.connectors),
                head_reading_count: candidate.head_readings.len(),
                shared_cases: candidate.shared_cases.clone(),
            })
            .collect()
    }
}

/// Distinguish the lexical check from attachment after considering alternatives.
/// This is model evidence, not a log of which rules ran or emitted issues.
#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct NominalAttachmentDebugEntry {
    pub kind: String,
    pub head_token: usize,
    pub dependent_token: usize,
    pub span: Span,
    pub lexical_compatibility: crate::morph::MorphCompatibility,
    pub alternatives: usize,
    pub source: String,
    pub decision: String,
    pub reason: String,
}

impl NominalAttachmentDebugEntry {
    fn collect_from(store: &LinguisticFactStore<'_>, limits: DebugLimits) -> Vec<Self> {
        store
            .agreement_graph()
            .edges()
            .iter()
            .filter(|edge| edge.kind.is_nominal_attachment())
            .take(limits.max_fact_items)
            .map(|edge| Self::from_edge(store, edge))
            .collect()
    }

    fn from_edge(
        store: &LinguisticFactStore<'_>,
        edge: &crate::syntax::AgreementGraphEdge<'_>,
    ) -> Self {
        let evidence = store.nominal_attachment_evidence(edge);
        Self {
            kind: format!("{:?}", edge.kind),
            head_token: edge.right.token_index.get(),
            dependent_token: edge.left.token_index.get(),
            span: edge.span,
            lexical_compatibility: edge.constraint.compatibility(),
            alternatives: evidence.alternatives,
            source: format!("{:?}", evidence.source),
            decision: format!("{:?}", evidence.decision),
            reason: format!("{:?}", evidence.reason),
        }
    }
}
