/// Adds the non-adjacent modifier edge inside one bounded two-modifier nominal
/// group. The adjacent modifier remains owned by `attributive_relations`, so
/// each semantic modifier/head pair is emitted once.
fn bounded_nominal_group_attributive_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
    preposition_registry: &crate::morph::PrepositionGovernmentRegistry,
) -> Vec<MorphosyntacticRelation<'a>> {
    short_nominal_group_candidates(tokens, 2)
        .into_iter()
        .filter(|group| group.modifiers.len() == 2)
        .filter_map(|group| {
            let resolved = resolve_nominal_group_roles(group, analyses_for_token)?;
            let structural = resolved.structural();
            let first = resolved.modifiers().first()?;
            let second = resolved.modifiers().get(1)?;
            let head = resolved.head();

            // `resolve_nominal_group_roles` has already projected these slots
            // into modifier-only readings. Requiring every original lexical
            // reading to be modifier-like here would reintroduce ambiguity that
            // the bounded group itself has just resolved (`этот` ADJ/NPRO,
            // possessive adjective/verb homonyms, and similar cases).
            let first_analyses =
                prefer_specific_inflection_analyses(first.analyses().to_vec());
            let second_analyses =
                prefer_specific_inflection_analyses(second.analyses().to_vec());
            let head_analyses = project_proven_attributive_head_analyses(
                &head.structural().token,
                head.analyses().to_vec(),
            );
            if first_analyses.is_empty()
                || second_analyses.is_empty()
                || head_analyses.is_empty()
            {
                return None;
            }

            let modifier_index = first.structural().token_index.get();
            if modifier_is_fixed_prepositional_complement(tokens, modifier_index, preposition_registry) {
                return None;
            }
            let head_index = head.structural().token_index.get();
            let bounded_pronominal_role_is_licensed =
                bounded_pronominal_modifier_role_is_licensed(
                    tokens,
                    modifier_index,
                    &first_analyses,
                    &second_analyses,
                    &head_analyses,
                    analyses_for_token,
                );
            if !attributive_context_is_safe(tokens, modifier_index, analyses_for_token)
                || crate::morph::adjective_government_allows_nominal_complement(
                    &first_analyses,
                    &head_analyses,
                )
                || crate::morph::distributive_period_allows_number_mismatch(
                    &first_analyses,
                    &head_analyses,
                )
                || crate::morph::partitive_quantifier_allows_preposed_dependent(
                    &first_analyses,
                    &head_analyses,
                )
                || attributive_relation_has_competing_right_head(
                    tokens,
                    head_index,
                    &first_analyses,
                    &head_analyses,
                    analyses_for_token,
                )
                || attributive_relation_has_unresolved_proper_name_inflection(
                    &head.structural().token,
                    &first_analyses,
                    &head_analyses,
                )
                || (!bounded_pronominal_role_is_licensed
                    && attributive_relation_has_competing_nonmodifier_role(
                        tokens,
                        modifier_index,
                        head_index,
                        &first.structural().token,
                        &first_analyses,
                        &head_analyses,
                        analyses_for_token,
                    ))
            {
                return None;
            }

            let constraint = MorphosyntacticConstraint::Agreement(
                agreement_check_for_analyses(
                    crate::morph::AgreementRelationKind::AdjectiveNoun,
                    &first_analyses,
                    &head_analyses,
                ),
            );
            Some(morphosyntactic_relation(
                MorphosyntacticRelationKind::AttributiveAgreement,
                MorphosyntacticRole::Modifier,
                first.structural().token_index.get(),
                first.structural().token.clone(),
                first_analyses,
                MorphosyntacticRole::Head,
                head.structural().token_index.get(),
                head.structural().token.clone(),
                head_analyses,
                structural.span,
                structural.confidence,
                structural.blockers.clone(),
                constraint,
            ))
        })
        .collect()
}


fn bounded_pronominal_modifier_role_is_licensed(
    tokens: &[Token<'_>],
    modifier_index: usize,
    first_analyses: &[crate::morph::MorphAnalysis],
    second_analyses: &[crate::morph::MorphAnalysis],
    head_analyses: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let first_is_pronominal_modifier = first_analyses.iter().any(|analysis| {
        analysis.features.normalized_tags.contains("apro")
            && analysis_can_be_attributive_modifier(analysis)
    });
    if !first_is_pronominal_modifier
        || !attributive_modifier_agrees_with_nominal(second_analyses, head_analyses)
    {
        return false;
    }
    previous_word_token(tokens, modifier_index).is_some_and(|predicate_index| {
        only_whitespace_between(tokens, predicate_index, modifier_index)
            && readings_prove_predicate_role(&analyses_for_token(predicate_index))
    })
}
