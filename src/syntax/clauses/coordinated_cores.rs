fn clause_core_from_coordinated_subject<'a>(
    group: &CoordinationGroup<'a>,
    tokens: &[Token<'a>],
    morphosyntax: &MorphosyntaxDocument<'a>,
    islands: &SyntacticIslandMap,
) -> Option<ClauseCore<'a>> {
    let edge = coordinated_subject_predicate_edge(group, morphosyntax, islands, tokens)?;
    if !edge.confidence.is_actionable() || !edge.blockers.is_empty() {
        return None;
    }
    let subject_island = islands.island_for_token(edge.left.token_index.get())?;
    let predicate_island = islands.island_for_token(edge.right.token_index.get())?;
    if subject_island.id != predicate_island.id || !subject_island.is_actionable() {
        return None;
    }
    let predicate_kind = clause_predicate_kind(&edge.right.analyses);
    if predicate_kind == ClausePredicateKind::Ambiguous {
        return None;
    }
    Some(ClauseCore {
        id: 0,
        island_id: subject_island.id,
        subject: edge.left,
        subject_span: group.span,
        coordination_group_id: Some(group.id),
        predicate: edge.right,
        subject_position: ClauseSubjectPosition::Preposed,
        predicate_kind,
        source: ClauseCoreSource::CoordinatedSubjectPredicateAgreement,
        span: edge.span,
        confidence: edge.confidence.min(subject_island.confidence),
        blockers: Vec::new(),
    })
}
