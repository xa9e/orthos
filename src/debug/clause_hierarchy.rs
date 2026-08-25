#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClauseDependencyHierarchyDebugSnapshot {
    pub root_ids: Vec<usize>,
    pub max_depth: Option<usize>,
    pub nodes: Vec<ClauseDependencyNodeDebugEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClauseDependencyNodeDebugEntry {
    pub id: usize,
    pub predicate_core_id: usize,
    pub island_id: usize,
    pub predicate: String,
    pub predicate_token: usize,
    pub incoming_links: Vec<usize>,
    pub outgoing_links: Vec<usize>,
    pub depth: Option<usize>,
    pub confidence: String,
    pub blockers: Vec<String>,
    pub actionable: bool,
    pub root: bool,
}

impl ClauseDependencyHierarchyDebugSnapshot {
    fn from_hierarchy(
        hierarchy: &crate::syntax::ClauseDependencyHierarchy<'_>,
        limit: usize,
    ) -> Self {
        Self {
            root_ids: hierarchy.root_ids().to_vec(),
            max_depth: hierarchy.max_depth(),
            nodes: hierarchy
                .nodes()
                .iter()
                .take(limit)
                .map(ClauseDependencyNodeDebugEntry::from_node)
                .collect(),
        }
    }
}

impl ClauseDependencyNodeDebugEntry {
    fn from_node(node: &crate::syntax::ClauseDependencyNode<'_>) -> Self {
        Self {
            id: node.id,
            predicate_core_id: node.predicate_core_id,
            island_id: node.island_id,
            predicate: node.predicate.token.text.to_owned(),
            predicate_token: node.predicate.token_index.get(),
            incoming_links: node.incoming_links.clone(),
            outgoing_links: node.outgoing_links.clone(),
            depth: node.depth,
            confidence: format!("{:?}", node.confidence),
            blockers: node
                .blockers
                .iter()
                .map(|blocker| format!("{blocker:?}"))
                .collect(),
            actionable: node.is_actionable(),
            root: node.is_root(),
        }
    }
}
