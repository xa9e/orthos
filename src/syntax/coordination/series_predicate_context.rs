fn predicate_series_context<'a>(
    source: &CoordinationSeriesSource<'_, 'a>,
    leading_index: usize,
    group: &CoordinationGroup<'a>,
    blockers: &mut Vec<CoordinationSeriesBlocker>,
) -> (
    Option<CoordinationSeriesContextKind>,
    Option<CoordinationHeadContext<'a>>,
    Option<crate::morph::Case>,
) {
    let tokens = source.tokens;
    let ambiguity = source.ambiguity;
    let predicate_cores = source.predicate_cores;
    let islands = source.islands;
    let Some(first_member) = group.members.first() else {
        blockers.push(CoordinationSeriesBlocker::MissingSharedSubjectPredicateContext);
        return (None, None, None);
    };
    let Some(first_predicate) = predicate_core_for_series_member(predicate_cores, first_member) else {
        blockers.push(CoordinationSeriesBlocker::NonFinitePredicateMember);
        return (None, None, None);
    };
    let lower_bound = islands
        .island_for_token(first_member.token_index.get())
        .filter(|island| island.is_actionable())
        .map(|island| island.token_range.start().get())
        .unwrap_or(0);
    let Some(subject) = local_preposed_subject(
        tokens,
        ambiguity,
        lower_bound,
        first_predicate,
    ) else {
        blockers.push(CoordinationSeriesBlocker::MissingSharedSubjectPredicateContext);
        return (None, None, None);
    };
    if subject.token_index.get() >= leading_index {
        blockers.push(CoordinationSeriesBlocker::MissingSharedSubjectPredicateContext);
        return (None, None, None);
    }

    for member in &group.members {
        let Some(predicate) = predicate_core_for_series_member(predicate_cores, member) else {
            blockers.push(CoordinationSeriesBlocker::NonFinitePredicateMember);
            return (None, None, None);
        };
        if !coordination_subject_predicate_pair_is_compatible(
            &subject.analyses,
            &predicate.predicate.analyses,
        ) {
            blockers.push(CoordinationSeriesBlocker::SubjectPredicateConflict);
            return (None, None, None);
        }
    }

    (
        Some(CoordinationSeriesContextKind::SharedSubjectPredicates),
        Some(CoordinationHeadContext {
            token_index: subject.token_index,
            token: subject.token,
            analyses: subject.analyses,
        }),
        None,
    )
}

fn predicate_core_for_series_member<'b, 'a>(
    predicate_cores: &'b [PredicateCore<'a>],
    member: &CoordinationMember<'a>,
) -> Option<&'b PredicateCore<'a>> {
    predicate_cores.iter().find(|predicate| {
        predicate.is_actionable()
            && predicate.is_finite_verbal()
            && predicate.predicate.token_index == member.token_index
    })
}
