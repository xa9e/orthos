pub fn prepositional_scope_groups_from_facts<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    morphosyntax: &MorphosyntaxDocument<'a>,
    islands: &SyntacticIslandMap,
) -> Vec<PrepositionalScopeGroup<'a>> {
    let prepositions = SYNTAX_PREPOSITION_GOVERNMENT.prepositions();
    let candidates = preposition_governed_nominal_group_candidates(tokens, &prepositions, 3);
    let mut out = Vec::new();

    for candidate in candidates {
        let Some(resolved) = resolve_nominal_group_roles(candidate.group.clone(), &|token_index| {
            ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(token_index))
                .to_vec()
        }) else {
            continue;
        };
        let mut blockers = Vec::new();
        let head_index = resolved.head().structural().token_index.get();
        let government = morphosyntax
            .relations_by_kind(MorphosyntacticRelationKind::PrepositionCaseGovernment)
            .find(|relation| {
                relation.governor.token_index == candidate.governor_token
                    && relation.dependent.token_index.get() == head_index
            });
        let confidence = government
            .map(|relation| candidate.confidence.min(relation.confidence))
            .unwrap_or(SyntaxConfidence::Ambiguous);
        match government {
            None => blockers.push(PrepositionalScopeBlocker::MissingGovernmentRelation),
            Some(relation) if !relation.is_actionable() => {
                blockers.push(PrepositionalScopeBlocker::MissingGovernmentRelation)
            }
            Some(relation)
                if relation.constraint.compatibility() != crate::morph::MorphCompatibility::Compatible =>
            {
                blockers.push(PrepositionalScopeBlocker::GovernmentConflict)
            }
            Some(_) => {}
        }

        for modifier in resolved.modifiers() {
            let modifier_index = modifier.structural().token_index;
            let agreement = morphosyntax
                .relations_by_kind(MorphosyntacticRelationKind::AttributiveAgreement)
                .find(|relation| {
                    relation.governor.token_index == modifier_index
                        && relation.dependent.token_index.get() == head_index
                });
            match agreement {
                None => blockers.push(PrepositionalScopeBlocker::MissingModifierAgreement),
                Some(relation) if !relation.is_actionable() => {
                    blockers.push(PrepositionalScopeBlocker::MissingModifierAgreement)
                }
                Some(relation)
                    if relation.constraint.compatibility()
                        != crate::morph::MorphCompatibility::Compatible =>
                {
                    blockers.push(PrepositionalScopeBlocker::ModifierAgreementConflict)
                }
                Some(_) => {}
            }
        }

        let member_indices = std::iter::once(candidate.governor_token.get())
            .chain(resolved.modifiers().iter().map(|modifier| {
                modifier.structural().token_index.get()
            }))
            .chain(std::iter::once(head_index))
            .collect::<Vec<_>>();
        let island_id = member_indices
            .first()
            .and_then(|index| islands.island_for_token(*index))
            .filter(|island| island.is_actionable())
            .map(|island| island.id);
        if island_id.is_none()
            || member_indices.iter().any(|index| {
                islands
                    .island_for_token(*index)
                    .is_none_or(|island| !island.is_actionable() || Some(island.id) != island_id)
            })
        {
            blockers.push(PrepositionalScopeBlocker::CrossIsland);
        }

        let mut governed_cases = resolved
            .head()
            .analyses()
            .iter()
            .filter_map(|analysis| analysis.features.case)
            .filter(|case| {
                SYNTAX_PREPOSITION_GOVERNMENT
                    .allows_case(candidate.governor.text, *case)
                    == crate::morph::MorphCompatibility::Compatible
            })
            .collect::<Vec<_>>();
        governed_cases.sort_unstable();
        governed_cases.dedup();
        if governed_cases.is_empty() {
            blockers.push(PrepositionalScopeBlocker::GovernmentConflict);
        }
        blockers.sort_unstable();
        blockers.dedup();
        let confidence = if blockers.is_empty() {
            confidence
        } else {
            SyntaxConfidence::Ambiguous
        };

        out.push(PrepositionalScopeGroup {
            id: out.len(),
            preposition_token: candidate.governor_token,
            preposition: candidate.governor,
            nominal_group: resolved,
            span: candidate.span,
            governed_cases,
            confidence,
            blockers,
        });
    }
    out
}
