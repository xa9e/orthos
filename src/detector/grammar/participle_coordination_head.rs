fn postpositive_participle_agrees_with_coordination_group(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    coordination_group_supports_edge(ctx, edge, true)
}

fn relative_pronoun_agrees_with_coordination_group(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    coordination_group_supports_edge(ctx, edge, false)
}

fn coordination_group_supports_edge(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
    require_shared_case: bool,
) -> bool {
    if crate::syntax::contrastive_shared_head_plural_alternative(
        ctx.tokens(), ctx.fact_store().ambiguity(), ctx.fact_store().islands(),
        edge, require_shared_case,
    ) {
        return true;
    }
    ctx.fact_store().coordination_groups().iter().any(|group| {
        if group.kind != crate::syntax::CoordinationGroupKind::NominalSubject
            || !group.is_actionable()
            || group
                .members
                .last()
                .is_none_or(|member| member.token_index != edge.right.token_index)
            || !edge_number_matches_or_is_ambiguous_group(edge, group)
        {
            return false;
        }
        if !require_shared_case {
            return true;
        }
        !group.shared_cases.is_empty()
            && edge.left.analyses.iter().any(|analysis| {
                analysis
                    .features
                    .case
                    .is_some_and(|case| group.shared_cases.contains(&case))
            })
    })
}

fn edge_number_matches_or_is_ambiguous_group(
    edge: &crate::syntax::AgreementGraphEdge<'_>,
    group: &crate::syntax::CoordinationGroup<'_>,
) -> bool {
    let observed_numbers = edge
        .left
        .analyses
        .iter()
        .filter_map(|analysis| analysis.features.number)
        .collect::<BTreeSet<_>>();
    if observed_numbers.len() != 1 {
        return false;
    }
    let observed_number = *observed_numbers.iter().next().unwrap();
    match group.agreement_number {
        Some(expected_number) if observed_number != expected_number => false,
        None if observed_number != crate::morph::Number::Plural => false,
        _ => true,
    }
}
