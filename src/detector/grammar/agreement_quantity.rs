fn quantified_subject_predicate_edge_is_reportable(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    !syncretic_inanimate_object_order_is_plausible(ctx, edge)
        && !syncretic_preverbal_object_has_postposed_subject(ctx, edge)
}
