fn refine_nested_dependencies_from_junctions<'a>(
    links: &mut [ClauseDependencyLink<'a>],
    junctions: &[ClauseJunction<'a>],
) {
    for junction in junctions.iter().filter(|junction| junction.is_actionable()) {
        let Some(continuation) = junction.continuation_predicate.as_ref() else {
            continue;
        };
        let Some(inner_predicate) = junction.inner_predicate.as_ref() else {
            continue;
        };

        if let Some(outer) = links.iter_mut().find(|link| {
            link.marker.span.start == junction.outer_marker.span.start
                && link.resolution == ClauseDependencyResolution::NestedRightContext
                && link.parent_predicate.is_some()
        }) {
            outer.dependent_predicate = Some(continuation.clone());
            outer.boundary_evidence_predicate = Some(continuation.clone());
            outer.refinement_junction = Some(junction.id);
            outer.resolution = ClauseDependencyResolution::NestedContinuation;
            outer.blockers.retain(|blocker| {
                !matches!(
                    blocker,
                    ClauseDependencyBlocker::NestedMarkerBeforeDependent
                        | ClauseDependencyBlocker::MissingDependentPredicate
                )
            });
            outer.confidence = outer.confidence.min(junction.confidence);
        }

        if let Some(inner) = links.iter_mut().find(|link| {
            link.marker.span.start == junction.inner_marker.span.start
                && link
                    .blockers
                    .contains(&ClauseDependencyBlocker::UnresolvedParentMarker)
        }) {
            inner.parent_predicate = Some(continuation.clone());
            inner.dependent_predicate = Some(inner_predicate.clone());
            inner.boundary_evidence_predicate = Some(inner_predicate.clone());
            inner.refinement_junction = Some(junction.id);
            inner.order = ClauseDependencyOrder::DependentBeforeParent;
            inner.resolution = ClauseDependencyResolution::NestedInitialDependent;
            inner.blockers.retain(|blocker| {
                !matches!(
                    blocker,
                    ClauseDependencyBlocker::MissingParentPredicate
                        | ClauseDependencyBlocker::UnresolvedParentMarker
                )
            });
            if matches!(lower_ru(&inner.marker.canonical).as_str(), "когда" | "пока") {
                inner
                    .blockers
                    .retain(|blocker| *blocker != ClauseDependencyBlocker::AmbiguousMarker);
            }
            inner.confidence = inner.confidence.min(junction.confidence);
        }
    }
}
