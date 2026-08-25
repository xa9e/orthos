fn clause_core_from_zero_copula<'a>(core: &ZeroCopulaNominalCore<'a>) -> ClauseCore<'a> {
    ClauseCore {
        id: 0,
        island_id: core.island_id,
        subject: MorphosyntacticTerm {
            token_index: core.subject.token_index,
            token: core.subject.token.clone(),
            role: MorphosyntacticRole::Subject,
            analyses: core.subject.analyses.clone(),
        },
        subject_span: core.subject.token.span,
        coordination_group_id: None,
        predicate: MorphosyntacticTerm {
            token_index: core.predicate.token_index,
            token: core.predicate.token.clone(),
            role: MorphosyntacticRole::Predicate,
            analyses: core.predicate.analyses.clone(),
        },
        subject_position: ClauseSubjectPosition::Preposed,
        predicate_kind: ClausePredicateKind::Nominal,
        source: ClauseCoreSource::ZeroCopulaNominal,
        span: core.span,
        confidence: core.confidence,
        blockers: Vec::new(),
    }
}
