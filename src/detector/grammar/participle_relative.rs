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
