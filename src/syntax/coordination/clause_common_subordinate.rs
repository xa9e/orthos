fn infer_common_initial_subordinate_clause<'a>(
    sentence: SentenceSpan,
    tokens: &[Token<'a>],
    dependencies: &ClauseDependencyGraph<'a>,
    text: &str,
    left: &PredicateCore<'a>,
    right: &PredicateCore<'a>,
    left_start: usize,
) -> Option<ClauseCommonElement<'a>> {
    let link = dependencies.links().iter().find(|link| {
        link.is_actionable()
            && link.resolution == ClauseDependencyResolution::InitialDependent
            && link.order == ClauseDependencyOrder::DependentBeforeParent
            && link.parent_predicate.as_ref().is_some_and(|parent| {
                parent.token_index == left.predicate.token_index
            })
            && link.dependent_predicate.as_ref().is_some_and(|dependent| {
                sentence.contains(dependent.token.span.start)
                    && dependent.token.span.end < left_start
            })
            && is_safe_common_subordinate_marker(&link.marker.canonical)
    })?;
    if !predicates_have_parallel_finite_profile(left, right) {
        return None;
    }
    let comma = closing_comma_before_main_clause(tokens, link, left_start)?;
    let span = Span::new(link.marker.span.start, comma.span.start);
    if span.start >= span.end || !sentence.contains(span.start) {
        return None;
    }
    let surface = text.get(span.start..span.end)?.trim().to_owned();
    if surface.is_empty() {
        return None;
    }
    Some(ClauseCommonElement {
        kind: ClauseCommonElementKind::InitialSubordinateClause,
        token_index: crate::analysis::TokenIndex::new(link.marker.start_token()),
        token: tokens[link.marker.start_token()].clone(),
        span,
        surface,
        analyses: Vec::new(),
        source_dependency_link: Some(link.id),
        source_prepositional_scope: None,
        source_introductory_construction: None,
    })
}

fn closing_comma_before_main_clause<'a>(
    tokens: &[Token<'a>],
    link: &ClauseDependencyLink<'a>,
    left_start: usize,
) -> Option<Token<'a>> {
    let dependent_end = link.dependent_predicate.as_ref()?.token.span.end;
    let separators = tokens
        .iter()
        .filter(|token| {
            token.kind == TokenKind::Punctuation
                && dependent_end <= token.span.start
                && token.span.end <= left_start
        })
        .collect::<Vec<_>>();
    if separators.len() != 1 || separators[0].text != "," {
        return None;
    }
    Some(separators[0].clone())
}

fn is_safe_common_subordinate_marker(marker: &str) -> bool {
    matches!(lower_ru(marker).as_str(), "когда" | "если" | "пока")
}

fn predicates_have_parallel_finite_profile(
    left: &PredicateCore<'_>,
    right: &PredicateCore<'_>,
) -> bool {
    if !left.is_finite_verbal() || !right.is_finite_verbal() {
        return false;
    }
    left.predicate.analyses.iter().any(|left_analysis| {
        right.predicate.analyses.iter().any(|right_analysis| {
            let left_tense = left_analysis.features.tense;
            let right_tense = right_analysis.features.tense;
            let left_mood = left_analysis.features.mood;
            let right_mood = right_analysis.features.mood;
            optional_feature_compatible(left_mood, right_mood)
                && optional_feature_compatible(left_tense, right_tense)
        })
    })
}

fn optional_feature_compatible<T: Eq + Copy>(left: Option<T>, right: Option<T>) -> bool {
    left.zip(right).is_none_or(|(left, right)| left == right)
}
