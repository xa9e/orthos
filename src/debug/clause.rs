#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClauseBoundaryDebugEntry {
    pub marker: String,
    pub kind: String,
    pub confidence: String,
    pub span: Span,
    pub start_token: usize,
    pub end_token: usize,
}

impl ClauseBoundaryDebugEntry {
    fn from_boundary(boundary: &crate::syntax::ClauseBoundary) -> Self {
        Self {
            marker: boundary.marker.canonical.clone(),
            kind: format!("{:?}", boundary.kind),
            confidence: format!("{:?}", boundary.confidence),
            span: boundary.boundary_span,
            start_token: boundary.marker.start_token(),
            end_token: boundary.marker.end_token(),
        }
    }
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PredicateCoreDebugEntry {
    pub id: usize,
    pub island_id: usize,
    pub predicate: String,
    pub predicate_token: usize,
    pub predicate_kind: String,
    pub source: String,
    pub normalized_surface: Option<String>,
    pub confidence: String,
    pub actionable: bool,
    pub span: Span,
}

impl PredicateCoreDebugEntry {
    fn from_core(core: &crate::syntax::PredicateCore<'_>) -> Self {
        Self {
            id: core.id,
            island_id: core.island_id,
            predicate: core.predicate.token.text.to_owned(),
            predicate_token: core.predicate.token_index.get(),
            predicate_kind: format!("{:?}", core.predicate_kind),
            source: format!("{:?}", core.source),
            normalized_surface: core.normalized_surface.clone(),
            confidence: format!("{:?}", core.confidence),
            actionable: core.is_actionable(),
            span: core.predicate.token.span,
        }
    }
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClauseDependencyDebugEntry {
    pub id: usize,
    pub marker: String,
    pub marker_span: Span,
    pub kind: String,
    pub order: String,
    pub resolution: String,
    pub parent_predicate: Option<String>,
    pub dependent_predicate: Option<String>,
    pub boundary_evidence_predicate: Option<String>,
    pub coordination_conjunction: Option<String>,
    pub refinement_junction: Option<usize>,
    pub confidence: String,
    pub blockers: Vec<String>,
    pub actionable: bool,
    pub proves_subordinate_boundary: bool,
}

impl ClauseDependencyDebugEntry {
    fn from_link(link: &crate::syntax::ClauseDependencyLink<'_>) -> Self {
        Self {
            id: link.id,
            marker: link.marker.canonical.clone(),
            marker_span: link.marker.span,
            kind: format!("{:?}", link.kind),
            order: format!("{:?}", link.order),
            resolution: format!("{:?}", link.resolution),
            parent_predicate: link
                .parent_predicate
                .as_ref()
                .map(|term| term.token.text.to_owned()),
            dependent_predicate: link
                .dependent_predicate
                .as_ref()
                .map(|term| term.token.text.to_owned()),
            boundary_evidence_predicate: link
                .boundary_evidence_predicate
                .as_ref()
                .map(|term| term.token.text.to_owned()),
            coordination_conjunction: link
                .coordination_conjunction
                .as_ref()
                .map(|token| token.text.to_owned()),
            refinement_junction: link.refinement_junction,
            confidence: format!("{:?}", link.confidence),
            blockers: link
                .blockers
                .iter()
                .map(|blocker| format!("{blocker:?}"))
                .collect(),
            actionable: link.is_actionable(),
            proves_subordinate_boundary: link.proves_subordinate_boundary(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClauseJunctionDebugEntry {
    pub id: usize,
    pub outer_marker: String,
    pub inner_marker: String,
    pub inner_predicate: Option<String>,
    pub continuation_predicate: Option<String>,
    pub opening_comma_span: Option<Span>,
    pub closing_comma_span: Option<Span>,
    pub correlative: Option<String>,
    pub resolution: String,
    pub confidence: String,
    pub blockers: Vec<String>,
    pub actionable: bool,
    pub requires_opening_comma: bool,
}

impl ClauseJunctionDebugEntry {
    fn from_junction(junction: &crate::syntax::ClauseJunction<'_>) -> Self {
        Self {
            id: junction.id,
            outer_marker: junction.outer_marker.canonical.clone(),
            inner_marker: junction.inner_marker.canonical.clone(),
            inner_predicate: junction
                .inner_predicate
                .as_ref()
                .map(|term| term.token.text.to_owned()),
            continuation_predicate: junction
                .continuation_predicate
                .as_ref()
                .map(|term| term.token.text.to_owned()),
            opening_comma_span: junction.opening_comma_span,
            closing_comma_span: junction.closing_comma_span,
            correlative: junction
                .correlative
                .as_ref()
                .map(|token| token.text.to_owned()),
            resolution: format!("{:?}", junction.resolution),
            confidence: format!("{:?}", junction.confidence),
            blockers: junction
                .blockers
                .iter()
                .map(|blocker| format!("{blocker:?}"))
                .collect(),
            actionable: junction.is_actionable(),
            requires_opening_comma: junction.requires_opening_comma(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClauseCoreDebugEntry {
    pub id: usize,
    pub island_id: usize,
    pub subject: String,
    pub subject_token: usize,
    pub subject_span: Span,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordination_group_id: Option<usize>,
    pub predicate: String,
    pub predicate_token: usize,
    pub subject_position: String,
    pub predicate_kind: String,
    pub source: String,
    pub confidence: String,
    pub actionable: bool,
    pub span: Span,
}

impl ClauseCoreDebugEntry {
    fn from_core(core: &crate::syntax::ClauseCore<'_>) -> Self {
        Self {
            id: core.id,
            island_id: core.island_id,
            subject: core.subject.token.text.to_owned(),
            subject_token: core.subject.token_index.get(),
            subject_span: core.subject_span,
            coordination_group_id: core.coordination_group_id,
            predicate: core.predicate.token.text.to_owned(),
            predicate_token: core.predicate.token_index.get(),
            subject_position: format!("{:?}", core.subject_position),
            predicate_kind: format!("{:?}", core.predicate_kind),
            source: format!("{:?}", core.source),
            confidence: format!("{:?}", core.confidence),
            actionable: core.is_actionable(),
            span: core.span,
        }
    }
}
