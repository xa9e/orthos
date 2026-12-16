#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ClauseDependencyKind {
    Subordinate,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ClauseDependencyOrder {
    ParentBeforeDependent,
    DependentBeforeParent,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ClauseDependencyResolution {
    Direct,
    InitialDependent,
    CoordinatedDependent,
    NestedContinuation,
    NestedInitialDependent,
    NestedRightContext,
    Unresolved,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ClauseDependencyBlocker {
    AmbiguousMarker,
    MissingParentPredicate,
    MissingDependentPredicate,
    NestedMarkerBeforeDependent,
    UnresolvedParentMarker,
    CrossIsland,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ClauseDependencyLink<'a> {
    pub id: usize,
    pub kind: ClauseDependencyKind,
    pub marker: ClauseMarker,
    pub parent_predicate: Option<ClauseTerm<'a>>,
    pub dependent_predicate: Option<ClauseTerm<'a>>,
    pub boundary_evidence_predicate: Option<ClauseTerm<'a>>,
    pub coordination_conjunction: Option<Token<'a>>,
    pub refinement_junction: Option<usize>,
    pub order: ClauseDependencyOrder,
    pub resolution: ClauseDependencyResolution,
    pub confidence: SyntaxConfidence,
    pub blockers: Vec<ClauseDependencyBlocker>,
}

impl<'a> ClauseDependencyLink<'a> {
    pub fn is_actionable(&self) -> bool {
        matches!(
            self.resolution,
            ClauseDependencyResolution::Direct
                | ClauseDependencyResolution::InitialDependent
                | ClauseDependencyResolution::CoordinatedDependent
                | ClauseDependencyResolution::NestedContinuation
                | ClauseDependencyResolution::NestedInitialDependent
        ) && self.confidence.is_actionable()
            && self.blockers.is_empty()
            && self.parent_predicate.is_some()
            && self.dependent_predicate.is_some()
    }

    pub fn proves_subordinate_boundary(&self) -> bool {
        self.confidence.is_actionable()
            && self.parent_predicate.is_some()
            && self.boundary_evidence_predicate.is_some()
            && self
                .blockers
                .iter()
                .all(|blocker| matches!(blocker, ClauseDependencyBlocker::NestedMarkerBeforeDependent))
    }

    /// Weak temporal markers are also adverbs or particles. Require two
    /// separately proven finite subject-predicate cores, with the second
    /// subject immediately following the marker, before licensing a comma.
    pub fn proves_explicit_temporal_boundary(
        &self,
        text: &str,
        cores: &[ClauseCore<'_>],
    ) -> bool {
        if !matches!(self.marker.canonical.as_str(), "когда" | "пока")
            || self.order != ClauseDependencyOrder::ParentBeforeDependent
            || self.resolution != ClauseDependencyResolution::Direct
            || self.coordination_conjunction.is_some()
            || self.blockers.iter().any(|b| *b != ClauseDependencyBlocker::AmbiguousMarker)
        {
            return false;
        }
        let (Some(parent), Some(dependent)) = (&self.parent_predicate, &self.dependent_predicate) else {
            return false;
        };
        let find_core = |index| cores.iter().find(|core| {
            core.predicate.token_index == index && core.is_actionable() && core.is_finite_verbal()
        });
        let (Some(left), Some(right)) = (
            find_core(parent.token_index), find_core(dependent.token_index),
        ) else {
            return false;
        };
        if left.island_id != right.island_id
            || left.span.end > self.marker.span.start
            || right.subject_position != ClauseSubjectPosition::Preposed
            || right.subject_span.start < self.marker.span.end
        {
            return false;
        }
        let gap = &text[self.marker.span.end..right.subject_span.start];
        !gap.is_empty() && !gap.contains(['\n', '\r']) && gap.chars().all(char::is_whitespace)
    }

}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ClauseDependencyGraph<'a> {
    links: Vec<ClauseDependencyLink<'a>>,
    junctions: Vec<ClauseJunction<'a>>,
    hierarchy: ClauseDependencyHierarchy<'a>,
}

impl<'a> ClauseDependencyGraph<'a> {
    pub fn from_facts(
        text: &str,
        tokens: &[Token<'a>],
        boundaries: &ClauseBoundaryMap,
        predicate_cores: &[PredicateCore<'a>],
        islands: &SyntacticIslandMap,
    ) -> Self {
        Self::from_sentences(text, tokens, boundaries, predicate_cores, islands, &sentence_spans(text))
    }

    fn from_sentences(
        text: &str,
        tokens: &[Token<'a>],
        boundaries: &ClauseBoundaryMap,
        predicate_cores: &[PredicateCore<'a>],
        islands: &SyntacticIslandMap,
        sentences: &[SentenceSpan],
    ) -> Self {
        let mut links = Vec::new();
        let mut junctions = Vec::new();
        for &sentence in sentences {
            let sentence_boundaries = boundaries
                .boundaries()
                .iter()
                .filter(|boundary| sentence.contains(boundary.marker.span.start))
                .collect::<Vec<_>>();
            let sentence_predicates = predicate_cores
                .iter()
                .filter(|core| sentence.contains(core.predicate.token.span.start))
                .collect::<Vec<_>>();
            let sentence_link_start = links.len();
            for boundary in &sentence_boundaries {
                if !matches!(
                    boundary.marker.kind,
                    ClauseMarkerKind::Subordinator | ClauseMarkerKind::MultiwordSubordinator
                ) {
                    continue;
                }
                let link = build_clause_dependency_link(
                    links.len(),
                    boundary,
                    &sentence_boundaries,
                    &sentence_predicates,
                    tokens,
                    &links[sentence_link_start..],
                    islands,
                );
                links.push(link);
            }
            let sentence_junction_start = junctions.len();
            junctions.extend(clause_junctions_for_sentence(
                sentence_junction_start,
                sentence,
                text,
                tokens,
                &links[sentence_link_start..],
                &sentence_predicates,
            ));
            refine_nested_dependencies_from_junctions(
                &mut links[sentence_link_start..],
                &junctions[sentence_junction_start..],
            );
        }
        let hierarchy = clause_dependency_hierarchy_from_facts(predicate_cores, &links);
        Self {
            links,
            junctions,
            hierarchy,
        }
    }

    pub fn links(&self) -> &[ClauseDependencyLink<'a>] {
        &self.links
    }

    pub fn junctions(&self) -> &[ClauseJunction<'a>] {
        &self.junctions
    }

    pub fn hierarchy(&self) -> &ClauseDependencyHierarchy<'a> {
        &self.hierarchy
    }

    pub fn link_for_marker_start(&self, byte_start: usize) -> Option<&ClauseDependencyLink<'a>> {
        self.links
            .iter()
            .find(|link| link.marker.span.start == byte_start)
    }
}

fn predicate_term_from_core<'a>(core: &PredicateCore<'a>) -> ClauseTerm<'a> {
    core.predicate.clone()
}
