#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClauseCoordinationDebugEntry {
    pub id: usize,
    pub conjunction: String,
    pub conjunction_span: Span,
    pub kind: String,
    pub left_predicate: String,
    pub right_predicate: String,
    pub left_subject: Option<String>,
    pub right_subject: Option<String>,
    pub shared_subject: Option<String>,
    pub left_subject_inherited: bool,
    pub common_element: Option<String>,
    pub common_element_kind: Option<String>,
    pub common_element_source_dependency: Option<usize>,
    pub common_element_source_prepositional_scope: Option<usize>,
    pub common_element_source_introductory_construction: Option<usize>,
    pub comma_span: Option<Span>,
    pub separator_gap: Span,
    pub confidence: String,
    pub blockers: Vec<String>,
    pub actionable: bool,
    pub requires_comma: bool,
    pub forbids_comma_due_to_common_element: bool,
}

impl ClauseCoordinationDebugEntry {
    fn from_link(link: &crate::syntax::ClauseCoordinationLink<'_>) -> Self {
        Self {
            id: link.id,
            conjunction: link.conjunction.text.to_owned(),
            conjunction_span: link.conjunction.span,
            kind: format!("{:?}", link.kind),
            left_predicate: link.left_predicate.token.text.to_owned(),
            right_predicate: link.right_predicate.token.text.to_owned(),
            left_subject: link
                .left_subject
                .as_ref()
                .map(|term| term.token.text.to_owned()),
            right_subject: link
                .right_subject
                .as_ref()
                .map(|term| term.token.text.to_owned()),
            shared_subject: link
                .shared_subject
                .as_ref()
                .map(|term| term.token.text.to_owned()),
            left_subject_inherited: link.left_subject_inherited,
            common_element: link
                .common_element
                .as_ref()
                .map(|element| element.surface.clone()),
            common_element_kind: link
                .common_element
                .as_ref()
                .map(|element| format!("{:?}", element.kind)),
            common_element_source_dependency: link
                .common_element
                .as_ref()
                .and_then(|element| element.source_dependency_link),
            common_element_source_prepositional_scope: link
                .common_element
                .as_ref()
                .and_then(|element| element.source_prepositional_scope),
            common_element_source_introductory_construction: link
                .common_element
                .as_ref()
                .and_then(|element| element.source_introductory_construction),
            comma_span: link.comma_span,
            separator_gap: link.separator_gap,
            confidence: format!("{:?}", link.confidence),
            blockers: link
                .blockers
                .iter()
                .map(|blocker| format!("{blocker:?}"))
                .collect(),
            actionable: link.is_actionable(),
            requires_comma: link.requires_comma(),
            forbids_comma_due_to_common_element: link
                .forbids_comma_due_to_common_element(),
        }
    }
}
