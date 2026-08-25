fn build_clause_dependency_link<'a>(
    id: usize,
    boundary: &ClauseBoundary,
    sentence_boundaries: &[&ClauseBoundary],
    predicates: &[&PredicateCore<'a>],
    tokens: &[Token<'a>],
    previous_links: &[ClauseDependencyLink<'a>],
    islands: &SyntacticIslandMap,
) -> ClauseDependencyLink<'a> {
    let marker = &boundary.marker;
    let marker_island = islands.island_for_token(marker.start_token());
    let mut blockers = Vec::new();
    if !marker.confidence.is_actionable() {
        blockers.push(ClauseDependencyBlocker::AmbiguousMarker);
    }

    let left = predicates
        .iter()
        .copied()
        .filter(|core| core.predicate.token.span.end <= marker.span.start)
        .max_by_key(|core| core.predicate.token.span.end);
    let first_right = predicates
        .iter()
        .copied()
        .filter(|core| marker.span.end <= core.predicate.token.span.start)
        .min_by_key(|core| core.predicate.token.span.start);
    let coordination_conjunction = previous_word_token(tokens, marker.start_token())
        .filter(|index| only_whitespace_between(tokens, *index, marker.start_token()))
        .filter(|index| is_coordination_conjunction(tokens[*index].text))
        .map(|index| tokens[index].clone());
    let coordinated_predecessor = coordination_conjunction.as_ref().and_then(|conjunction| {
        previous_links.iter().rev().find(|link| {
            link.confidence.is_actionable()
                && link.parent_predicate.is_some()
                && left.is_some_and(|left| {
                    link.boundary_evidence_predicate.as_ref().is_some_and(|predicate| {
                        predicate.token_index == left.predicate.token_index
                            && predicate.token.span.end <= conjunction.span.start
                    })
                })
        })
    });

    let is_initial = boundary.kind == ClauseBoundaryKind::SentenceStartMarker;
    let (parent, direct_dependent, evidence, order, resolution) = if is_initial {
        let dependent = first_right;
        let parent = dependent.and_then(|dependent| {
            predicates
                .iter()
                .copied()
                .filter(|core| core.predicate.token.span.start > dependent.predicate.token.span.end)
                .min_by_key(|core| core.predicate.token.span.start)
        });
        (
            parent,
            dependent,
            dependent,
            ClauseDependencyOrder::DependentBeforeParent,
            if parent.is_some() && dependent.is_some() {
                ClauseDependencyResolution::InitialDependent
            } else {
                ClauseDependencyResolution::Unresolved
            },
        )
    } else if let (Some(previous), Some(dependent)) = (coordinated_predecessor, first_right) {
        (
            previous.parent_predicate.as_ref().and_then(|parent| {
                predicates
                    .iter()
                    .copied()
                    .find(|core| core.predicate.token_index == parent.token_index)
            }),
            Some(dependent),
            Some(dependent),
            ClauseDependencyOrder::ParentBeforeDependent,
            ClauseDependencyResolution::CoordinatedDependent,
        )
    } else {
        let unresolved_parent_marker = left.is_some_and(|parent| {
            sentence_boundaries.iter().any(|previous| {
                previous.marker.span.start < marker.span.start
                    && previous.marker.span.end <= marker.span.start
                    && previous.marker.span.start > parent.predicate.token.span.end
                    && matches!(
                        previous.marker.kind,
                        ClauseMarkerKind::Subordinator | ClauseMarkerKind::MultiwordSubordinator
                    )
                    && previous.kind != ClauseBoundaryKind::SuppressedSafeZone
            })
        });
        let nested = first_right.is_some_and(|dependent| {
            sentence_boundaries.iter().any(|nested| {
                nested.marker.span.start > marker.span.end
                    && nested.marker.span.start < dependent.predicate.token.span.start
                    && matches!(
                        nested.marker.kind,
                        ClauseMarkerKind::Subordinator | ClauseMarkerKind::MultiwordSubordinator
                    )
                    && nested.kind != ClauseBoundaryKind::SuppressedSafeZone
            })
        });
        if nested {
            blockers.push(ClauseDependencyBlocker::NestedMarkerBeforeDependent);
        }
        if unresolved_parent_marker {
            blockers.push(ClauseDependencyBlocker::UnresolvedParentMarker);
        }
        let resolved_parent = (!unresolved_parent_marker).then_some(left).flatten();
        (
            resolved_parent,
            (!nested).then_some(first_right).flatten(),
            first_right,
            ClauseDependencyOrder::ParentBeforeDependent,
            if resolved_parent.is_some() && first_right.is_some() {
                if nested {
                    ClauseDependencyResolution::NestedRightContext
                } else {
                    ClauseDependencyResolution::Direct
                }
            } else {
                ClauseDependencyResolution::Unresolved
            },
        )
    };

    if parent.is_none() {
        blockers.push(ClauseDependencyBlocker::MissingParentPredicate);
    }
    if evidence.is_none() {
        blockers.push(ClauseDependencyBlocker::MissingDependentPredicate);
    }
    if let Some(marker_island) = marker_island {
        if parent.is_some_and(|core| core.island_id != marker_island.id)
            || evidence.is_some_and(|core| core.island_id != marker_island.id)
        {
            blockers.push(ClauseDependencyBlocker::CrossIsland);
        }
    } else {
        blockers.push(ClauseDependencyBlocker::CrossIsland);
    }
    let initial_structure_proves_weak_marker = is_initial
        && parent.is_some()
        && direct_dependent.is_some()
        && matches!(lower_ru(&marker.canonical).as_str(), "когда" | "пока");
    let coordinated_structure_proves_marker =
        resolution == ClauseDependencyResolution::CoordinatedDependent
            && parent.is_some()
            && direct_dependent.is_some();
    if initial_structure_proves_weak_marker || coordinated_structure_proves_marker {
        blockers.retain(|blocker| *blocker != ClauseDependencyBlocker::AmbiguousMarker);
    }
    blockers.sort_unstable();
    blockers.dedup();
    let confidence = if initial_structure_proves_weak_marker || coordinated_structure_proves_marker {
        SyntaxConfidence::Strong
    } else {
        boundary.confidence.min(marker.confidence)
    };

    ClauseDependencyLink {
        id,
        kind: ClauseDependencyKind::Subordinate,
        marker: marker.clone(),
        parent_predicate: parent.map(predicate_term_from_core),
        dependent_predicate: direct_dependent.map(predicate_term_from_core),
        boundary_evidence_predicate: evidence.map(predicate_term_from_core),
        coordination_conjunction,
        refinement_junction: None,
        order,
        resolution,
        confidence,
        blockers,
    }
}
