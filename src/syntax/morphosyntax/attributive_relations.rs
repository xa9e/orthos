fn attributive_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
    preposition_registry: &crate::morph::PrepositionGovernmentRegistry,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut relations = adjacent_modifier_head_candidates(tokens)
        .into_iter()
        .filter_map(|candidate| {
            let left_index = token_index_by_span(tokens, candidate.left.span)?;
            let right_index = token_index_by_span(tokens, candidate.right.span)?;
            if modifier_is_fixed_prepositional_complement(tokens, left_index, preposition_registry) {
                return None;
            }
            let preposition_locked =
                attributive_relation_is_preposition_locked(tokens, left_index);
            let postpredicate_pronominal_locked =
                attributive_pronominal_modifier_is_postpredicate_locked(
                    tokens,
                    left_index,
                    analyses_for_token,
                );
            let modifier_role_locked = preposition_locked || postpredicate_pronominal_locked;
            if is_coordination_conjunction(candidate.right.text)
                || crate::morph::is_known_russian_preposition(candidate.right.text)
                || (!modifier_role_locked
                    && !attributive_context_is_safe(tokens, left_index, analyses_for_token))
            {
                return None;
            }
            let left_analyses = if modifier_role_locked {
                project_context_locked_attributive_modifier_analyses(
                    &candidate.left,
                    analyses_for_token(left_index),
                )
            } else {
                project_proven_attributive_modifier_analyses(
                    &candidate.left,
                    analyses_for_token(left_index),
                )
            };
            let right_analyses = if modifier_role_locked {
                project_context_locked_attributive_head_analyses(
                    &candidate.right,
                    analyses_for_token(right_index),
                )
            } else {
                let proven = project_proven_attributive_head_analyses(
                    &candidate.right,
                    analyses_for_token(right_index),
                );
                if proven.is_empty() && !left_analyses.is_empty() {
                    project_contextual_head_after_proven_modifier(
                        &candidate.right,
                        analyses_for_token(right_index),
                        &left_analyses,
                    )
                } else {
                    proven
                }
            };
            if left_analyses.is_empty() || right_analyses.is_empty() {
                return None;
            }
            if preposition_locked && prepositional_modifier_has_genitive_attachment_alternative(
                tokens, left_index, right_index, &left_analyses, &right_analyses,
                analyses_for_token, preposition_registry,
            ) {
                return None;
            }
            if crate::morph::adjective_government_allows_nominal_complement(
                &left_analyses,
                &right_analyses,
            ) || crate::morph::distributive_period_allows_number_mismatch(
                &left_analyses,
                &right_analyses,
            ) || crate::morph::partitive_quantifier_allows_preposed_dependent(
                &left_analyses,
                &right_analyses,
            ) {
                return None;
            }
            if (!preposition_locked
                && attributive_relation_has_competing_right_head(
                    tokens,
                    right_index,
                    &left_analyses,
                    &right_analyses,
                    analyses_for_token,
                ))
                || attributive_relation_has_unresolved_proper_name_inflection(
                &candidate.right,
                &left_analyses,
                &right_analyses,
            ) || (!preposition_locked
                && attributive_relation_has_competing_nonmodifier_role(
                    tokens,
                    left_index,
                    right_index,
                    &candidate.left,
                    &left_analyses,
                    &right_analyses,
                    analyses_for_token,
                )) {
                return None;
            }
            let constraint = MorphosyntacticConstraint::Agreement(agreement_check_for_analyses(
                crate::morph::AgreementRelationKind::AdjectiveNoun,
                &left_analyses,
                &right_analyses,
            ));
            Some(morphosyntactic_relation(
                MorphosyntacticRelationKind::AttributiveAgreement,
                MorphosyntacticRole::Modifier,
                left_index,
                candidate.left,
                left_analyses,
                MorphosyntacticRole::Head,
                right_index,
                candidate.right,
                right_analyses,
                candidate.span,
                candidate.confidence,
                candidate.blockers,
                constraint,
            ))
        })
        .collect::<Vec<_>>();
    relations.extend(bounded_nominal_group_attributive_relations(
        tokens,
        analyses_for_token,
        preposition_registry,
    ));
    relations
}

fn attributive_modifier_agrees_with_nominal(
    modifier_analyses: &[crate::morph::MorphAnalysis],
    nominal_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    modifier_analyses
        .iter()
        .filter(|analysis| analysis_can_be_attributive_modifier(analysis))
        .any(|modifier| {
            nominal_analyses
                .iter()
                .filter(|analysis| {
                    matches!(
                        analysis.pos,
                        crate::morph::PartOfSpeech::Noun
                            | crate::morph::PartOfSpeech::Pronoun
                    )
                })
                .any(|head| match head.pos {
                    crate::morph::PartOfSpeech::Noun => {
                        crate::morph::adj_noun_agreement_check(modifier, head).compatibility
                            == crate::morph::MorphCompatibility::Compatible
                    }
                    crate::morph::PartOfSpeech::Pronoun => {
                        nominal_modifier_features_are_compatible(modifier, head)
                    }
                    _ => false,
                })
        })
}

fn nominal_modifier_features_are_compatible(
    modifier: &crate::morph::MorphAnalysis,
    head: &crate::morph::MorphAnalysis,
) -> bool {
    let cases_compatible = match (modifier.features.case, head.features.case) {
        (Some(left), Some(right)) => {
            left == right
                || matches!(
                    (left, right),
                    (crate::morph::Case::Locative, crate::morph::Case::Prepositional)
                        | (crate::morph::Case::Prepositional, crate::morph::Case::Locative)
                        | (crate::morph::Case::Partitive, crate::morph::Case::Genitive)
                        | (crate::morph::Case::Genitive, crate::morph::Case::Partitive)
                )
        }
        _ => true,
    };
    let numbers_compatible = match (modifier.features.number, head.features.number) {
        (Some(left), Some(right)) => left == right,
        _ => true,
    };
    let gender_is_relevant = matches!(
        (modifier.features.number, head.features.number),
        (Some(crate::morph::Number::Singular), _)
            | (_, Some(crate::morph::Number::Singular))
    );
    let genders_compatible = !gender_is_relevant
        || match (modifier.features.gender, head.features.gender) {
            (Some(left), Some(right)) => left == right,
            _ => true,
        };
    cases_compatible && numbers_compatible && genders_compatible
}
