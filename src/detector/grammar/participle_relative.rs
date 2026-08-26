fn postpositive_participle_agreement_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    agreement_graph_detector(
        rule,
        ctx,
        message,
        AgreementGraphEdgeKind::PostpositiveParticipleHead,
        |ctx, edge| !postpositive_participle_agrees_with_coordination_group(ctx, edge),
    )
}

fn participle_agreement_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    agreement_graph_detector(
        rule,
        ctx,
        message,
        AgreementGraphEdgeKind::ModifierHead,
        expanded_participle_modifier_head_edge,
    )
}

fn relative_pronoun_antecedent_agreement_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    agreement_graph_detector(
        rule,
        ctx,
        message,
        AgreementGraphEdgeKind::RelativePronounAntecedent,
        |ctx, edge| !relative_pronoun_agrees_with_coordination_group(ctx, edge),
    )
}

fn expanded_participle_modifier_head_edge(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    let words = word_tokens_in_span(ctx.tokens(), edge.span);
    if words.len() < 3
        || words.first().is_none_or(|token| token.span != edge.left.token.span)
        || words.last().is_none_or(|token| token.span != edge.right.token.span)
    {
        return false;
    }
    if words.len() == 3
        && ctx
            .morph
            .analyze(words[1].text)
            .iter()
            .any(|analysis| analysis.pos.can_modify_noun())
    {
        // A bounded two-modifier nominal group is already owned by
        // nominal_group_modifier_agreement_basic; do not duplicate it here.
        return false;
    }
    !crate::syntax::project_full_participle_analyses(ctx.morph.analyze(edge.left.token.text))
        .is_empty()
}
