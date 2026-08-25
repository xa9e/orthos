#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ClauseHierarchyBlocker {
    MultipleParents,
    UnresolvedDepth,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ClauseDependencyNode<'a> {
    pub id: usize,
    pub predicate_core_id: usize,
    pub island_id: usize,
    pub predicate: ClauseTerm<'a>,
    pub incoming_links: Vec<usize>,
    pub outgoing_links: Vec<usize>,
    pub depth: Option<usize>,
    pub confidence: SyntaxConfidence,
    pub blockers: Vec<ClauseHierarchyBlocker>,
}

impl ClauseDependencyNode<'_> {
    pub fn is_actionable(&self) -> bool {
        self.confidence.is_actionable() && self.blockers.is_empty() && self.depth.is_some()
    }

    pub fn is_root(&self) -> bool {
        self.is_actionable() && self.incoming_links.is_empty() && self.depth == Some(0)
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ClauseDependencyHierarchy<'a> {
    nodes: Vec<ClauseDependencyNode<'a>>,
    roots: Vec<usize>,
    parents: Vec<Vec<usize>>,
    children: Vec<Vec<usize>>,
}

impl<'a> ClauseDependencyHierarchy<'a> {
    pub fn nodes(&self) -> &[ClauseDependencyNode<'a>] {
        &self.nodes
    }

    pub fn root_ids(&self) -> &[usize] {
        &self.roots
    }

    pub fn root_nodes(&self) -> impl Iterator<Item = &ClauseDependencyNode<'a>> {
        self.roots.iter().filter_map(|id| self.nodes.get(*id))
    }

    pub fn node_for_predicate(
        &self,
        predicate: crate::analysis::TokenIndex,
    ) -> Option<&ClauseDependencyNode<'a>> {
        self.nodes
            .iter()
            .find(|node| node.predicate.token_index == predicate)
    }

    pub fn max_depth(&self) -> Option<usize> {
        self.nodes.iter().filter_map(|node| node.depth).max()
    }

    pub fn parent_ids(&self, node_id: usize) -> &[usize] {
        self.parents.get(node_id).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn child_ids(&self, node_id: usize) -> &[usize] {
        self.children.get(node_id).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn parent_node(&self, node_id: usize) -> Option<&ClauseDependencyNode<'a>> {
        let [parent_id] = self.parent_ids(node_id) else {
            return None;
        };
        self.nodes.get(*parent_id)
    }

    pub fn child_nodes(
        &self,
        node_id: usize,
    ) -> impl Iterator<Item = &ClauseDependencyNode<'a>> {
        self.child_ids(node_id)
            .iter()
            .filter_map(|id| self.nodes.get(*id))
    }

    pub fn ancestor_ids(&self, node_id: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut current = node_id;
        for _ in 0..self.nodes.len() {
            let [parent] = self.parent_ids(current) else {
                break;
            };
            if out.contains(parent) {
                break;
            }
            out.push(*parent);
            current = *parent;
        }
        out
    }

    pub fn is_ancestor(&self, ancestor_id: usize, descendant_id: usize) -> bool {
        self.ancestor_ids(descendant_id).contains(&ancestor_id)
    }

    pub fn lowest_common_ancestor(
        &self,
        left_id: usize,
        right_id: usize,
    ) -> Option<&ClauseDependencyNode<'a>> {
        if left_id >= self.nodes.len() || right_id >= self.nodes.len() {
            return None;
        }
        let left_lineage = std::iter::once(left_id)
            .chain(self.ancestor_ids(left_id))
            .collect::<BTreeSet<_>>();
        std::iter::once(right_id)
            .chain(self.ancestor_ids(right_id))
            .find(|candidate| left_lineage.contains(candidate))
            .and_then(|id| self.nodes.get(id))
    }
}

fn clause_dependency_hierarchy_from_facts<'a>(
    predicate_cores: &[PredicateCore<'a>],
    links: &[ClauseDependencyLink<'a>],
) -> ClauseDependencyHierarchy<'a> {
    let mut nodes = predicate_cores
        .iter()
        .filter(|core| core.is_actionable())
        .map(|core| ClauseDependencyNode {
            id: 0,
            predicate_core_id: core.id,
            island_id: core.island_id,
            predicate: core.predicate.clone(),
            incoming_links: Vec::new(),
            outgoing_links: Vec::new(),
            depth: None,
            confidence: core.confidence,
            blockers: Vec::new(),
        })
        .collect::<Vec<_>>();
    for (id, node) in nodes.iter_mut().enumerate() {
        node.id = id;
    }
    let by_predicate = nodes
        .iter()
        .map(|node| (node.predicate.token_index, node.id))
        .collect::<BTreeMap<_, _>>();

    let mut parents = vec![Vec::new(); nodes.len()];
    let mut children = vec![Vec::new(); nodes.len()];

    for link in links.iter().filter(|link| link.is_actionable()) {
        let (Some(parent), Some(dependent)) =
            (link.parent_predicate.as_ref(), link.dependent_predicate.as_ref())
        else {
            continue;
        };
        let (Some(parent_id), Some(dependent_id)) = (
            by_predicate.get(&parent.token_index).copied(),
            by_predicate.get(&dependent.token_index).copied(),
        ) else {
            continue;
        };
        nodes[parent_id].outgoing_links.push(link.id);
        nodes[dependent_id].incoming_links.push(link.id);
        children[parent_id].push(dependent_id);
        parents[dependent_id].push(parent_id);
    }

    for (id, node) in nodes.iter_mut().enumerate() {
        node.incoming_links.sort_unstable();
        node.incoming_links.dedup();
        node.outgoing_links.sort_unstable();
        node.outgoing_links.dedup();
        parents[id].sort_unstable();
        parents[id].dedup();
        children[id].sort_unstable();
        children[id].dedup();
        if parents[id].len() > 1 {
            node.blockers.push(ClauseHierarchyBlocker::MultipleParents);
        }
    }

    let roots = nodes
        .iter()
        .filter(|node| parents[node.id].is_empty())
        .map(|node| node.id)
        .collect::<Vec<_>>();
    for root in &roots {
        nodes[*root].depth = Some(0);
    }
    assign_clause_hierarchy_depths(&mut nodes, links, &by_predicate);
    for node in &mut nodes {
        if node.depth.is_none() {
            node.blockers.push(ClauseHierarchyBlocker::UnresolvedDepth);
        }
        node.blockers.sort_unstable();
        node.blockers.dedup();
    }

    ClauseDependencyHierarchy {
        nodes,
        roots,
        parents,
        children,
    }
}

fn assign_clause_hierarchy_depths(
    nodes: &mut [ClauseDependencyNode<'_>],
    links: &[ClauseDependencyLink<'_>],
    by_predicate: &BTreeMap<crate::analysis::TokenIndex, usize>,
) {
    for _ in 0..nodes.len() {
        let mut changed = false;
        for link in links.iter().filter(|link| link.is_actionable()) {
            let (Some(parent), Some(dependent)) =
                (link.parent_predicate.as_ref(), link.dependent_predicate.as_ref())
            else {
                continue;
            };
            let (Some(parent_id), Some(dependent_id)) = (
                by_predicate.get(&parent.token_index).copied(),
                by_predicate.get(&dependent.token_index).copied(),
            ) else {
                continue;
            };
            if nodes[dependent_id].incoming_links.len() != 1 {
                continue;
            }
            let Some(parent_depth) = nodes[parent_id].depth else {
                continue;
            };
            let depth = parent_depth + 1;
            if nodes[dependent_id].depth.is_none() {
                nodes[dependent_id].depth = Some(depth);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}
