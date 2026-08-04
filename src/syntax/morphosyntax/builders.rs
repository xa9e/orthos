fn attributive_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    adjacent_modifier_head_candidates(tokens)
        .into_iter()
        .filter_map(|candidate| {
            let left_index = token_index_by_span(tokens, candidate.left.span)?;
            let right_index = token_index_by_span(tokens, candidate.right.span)?;
            if is_coordination_conjunction(candidate.right.text)
                || crate::morph::is_known_russian_preposition(candidate.right.text)
                || !attributive_context_is_safe(tokens, left_index, analyses_for_token)
            {
                return None;
            }
            let left_analyses = project_proven_attributive_modifier_analyses(
                &candidate.left,
                analyses_for_token(left_index),
            );
            let right_analyses = project_proven_attributive_head_analyses(
                &candidate.right,
                analyses_for_token(right_index),
            );
            if left_analyses.is_empty() || right_analyses.is_empty() {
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
            if attributive_relation_has_competing_right_head(
                tokens,
                right_index,
                &left_analyses,
                &right_analyses,
                analyses_for_token,
            ) || attributive_relation_has_unresolved_proper_name_inflection(
                &candidate.right,
                &left_analyses,
                &right_analyses,
            ) || attributive_relation_has_competing_nonmodifier_role(
                tokens,
                left_index,
                right_index,
                &candidate.left,
                &left_analyses,
                &right_analyses,
                analyses_for_token,
            ) {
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
        .collect()
}

fn subject_predicate_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    adjacent_subject_predicate_candidates(tokens)
        .into_iter()
        .filter_map(|candidate| {
            let left_index = token_index_by_span(tokens, candidate.left.span)?;
            let right_index = token_index_by_span(tokens, candidate.right.span)?;
            let subject_readings = analyses_for_token(left_index);
            if !readings_prove_nominative_subject(&subject_readings)
                || !adjacent_subject_context_is_safe(
                    tokens,
                    left_index,
                    right_index,
                    &subject_readings,
                    analyses_for_token,
                )
            {
                return None;
            }
            let predicate_readings = analyses_for_token(right_index);
            if !readings_prove_predicate_role(&predicate_readings) {
                return None;
            }
            let left_analyses = project_subject_analyses(&candidate.left, subject_readings);
            let right_analyses = project_predicate_analyses(predicate_readings);
            if left_analyses.is_empty() || right_analyses.is_empty() {
                return None;
            }
            let constraint = MorphosyntacticConstraint::Agreement(agreement_check_for_analyses(
                crate::morph::AgreementRelationKind::SubjectPredicate,
                &left_analyses,
                &right_analyses,
            ));
            Some(morphosyntactic_relation(
                MorphosyntacticRelationKind::SubjectPredicateAgreement,
                MorphosyntacticRole::Subject,
                left_index,
                candidate.left,
                left_analyses,
                MorphosyntacticRole::Predicate,
                right_index,
                candidate.right,
                right_analyses,
                candidate.span,
                candidate.confidence,
                candidate.blockers,
                constraint,
            ))
        })
        .collect()
}

fn preposition_government_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
    preposition_registry: &crate::morph::PrepositionGovernmentRegistry,
) -> Vec<MorphosyntacticRelation<'a>> {
    let all_candidates = preposition_governed_nominal_group_candidates(
        tokens,
        &preposition_registry.prepositions(),
        3,
    );
    let fixed_governors = all_candidates
        .iter()
        .filter(|candidate| candidate.group.modifiers.is_empty())
        .filter(|candidate| {
            preposition_registry.allows_fixed_surface(
                candidate.governor.text,
                candidate.group.head.text,
            )
        })
        .map(|candidate| candidate.governor_token)
        .collect::<BTreeSet<_>>();
    let candidates = all_candidates
        .into_iter()
        .filter(|candidate| !fixed_governors.contains(&candidate.governor_token))
        .filter(|candidate| {
            preposition_candidate_has_safe_roles(
                candidate,
                analyses_for_token,
                preposition_registry,
            )
        })
        .collect::<Vec<_>>();

    candidates
        .iter()
        .filter(|candidate| {
            !candidates.iter().any(|other| {
                other.governor_token == candidate.governor_token
                    && other.group.end_token > candidate.group.end_token
            })
        })
        .filter_map(|candidate| {
            let left_index = candidate.governor_token;
            let right_index = candidate.group.end_token;
            let left_analyses = analyses_for_token(left_index);
            let right_analyses = project_preposition_head_analyses(
                &candidate.group.head,
                analyses_for_token(right_index),
            );
            if right_analyses.is_empty() {
                return None;
            }
            let constraint = MorphosyntacticConstraint::Government(
                crate::morph::preposition_government_check(
                    preposition_registry,
                    candidate.governor.text,
                    &right_analyses,
                ),
            );
            Some(morphosyntactic_relation(
                MorphosyntacticRelationKind::PrepositionCaseGovernment,
                MorphosyntacticRole::CaseGovernor,
                left_index,
                candidate.governor.clone(),
                left_analyses,
                MorphosyntacticRole::GovernedNominal,
                right_index,
                candidate.group.head.clone(),
                right_analyses,
                candidate.span,
                candidate.confidence,
                candidate.blockers.clone(),
                constraint,
            ))
        })
        .collect()
}

fn preposition_candidate_has_safe_roles(
    candidate: &GovernedNominalGroupCandidate<'_>,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
    preposition_registry: &crate::morph::PrepositionGovernmentRegistry,
) -> bool {
    if crate::morph::is_known_russian_preposition(candidate.group.head.text)
        || is_coordination_conjunction(candidate.group.head.text)
    {
        return false;
    }
    let head_analyses = project_preposition_head_analyses(
        &candidate.group.head,
        analyses_for_token(candidate.group.end_token),
    );
    if head_analyses.is_empty() {
        return false;
    }
    let government_check = crate::morph::preposition_government_check(
        preposition_registry,
        candidate.governor.text,
        &head_analyses,
    );
    if government_check.compatibility == crate::morph::MorphCompatibility::Incompatible
        && preposition_head_has_unresolved_name_inflection(
            &candidate.group.head,
            &head_analyses,
        )
    {
        return false;
    }
    if !candidate.group.modifiers.is_empty()
        && head_analyses
            .iter()
            .all(|analysis| analysis.pos == crate::morph::PartOfSpeech::Pronoun)
    {
        return false;
    }

    candidate.group.modifiers.iter().enumerate().all(|(offset, modifier)| {
        if crate::morph::is_known_russian_preposition(modifier.text)
            || is_coordination_conjunction(modifier.text)
        {
            return false;
        }
        let analyses = analyses_for_token(candidate.group.start_token + offset * 2);
        let has_modifier = analyses.iter().any(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Adjective
                    | crate::morph::PartOfSpeech::Participle
                    | crate::morph::PartOfSpeech::Numeral
            )
        });
        let has_nominal_boundary = analyses.iter().any(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Noun
                    | crate::morph::PartOfSpeech::Pronoun
            )
        });
        if !has_modifier {
            return false;
        }
        let agrees_with_head = analyses.iter().any(|modifier_analysis| {
            head_analyses.iter().any(|head_analysis| {
                crate::morph::adj_noun_agreement_check(
                    modifier_analysis,
                    head_analysis,
                )
                .compatibility
                    == crate::morph::MorphCompatibility::Compatible
            })
        });
        let has_participle = analyses
            .iter()
            .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Participle);
        let preposition_compatible_pronominals = analyses
            .iter()
            .filter(|analysis| {
                analysis.pos == crate::morph::PartOfSpeech::Adjective
                    && !analysis.features.normalized_tags.contains("anum")
                    && (analysis.features.normalized_tags.contains("apro")
                        || analysis.features.normalized_tags.contains("subx"))
            })
            .filter(|analysis| {
                analysis.features.case.is_some_and(|case| {
                    preposition_registry.allows_case(candidate.governor.text, case)
                        == crate::morph::MorphCompatibility::Compatible
                })
            })
            .collect::<Vec<_>>();
        let pronominal_continues_to_head = preposition_compatible_pronominals
            .iter()
            .any(|modifier_analysis| {
                head_analyses.iter().any(|head_analysis| {
                    nominal_modifier_features_are_compatible(
                        modifier_analysis,
                        head_analysis,
                    )
                })
            });
        if !preposition_compatible_pronominals.is_empty()
            && !pronominal_continues_to_head
        {
            return false;
        }
        !(has_nominal_boundary || has_participle) || agrees_with_head
    })
}

fn numeral_government_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut relations = Vec::new();

    let compound_candidates = compound_numeral_nominal_group_candidates(tokens, 3, 3)
        .into_iter()
        .filter(|candidate| candidate.is_actionable())
        .filter(|candidate| {
            nominal_group_roles_have_possible_analyses(&candidate.group, analyses_for_token)
        })
        .filter(|candidate| {
            candidate.numeral_phrase.components.iter().all(|component| {
                analyses_may_govern_quantity(&analyses_for_token(component.token_index))
            })
        })
        .collect::<Vec<_>>();
    let subsumed_pairs: BTreeSet<(usize, usize)> = compound_candidates
        .iter()
        .filter(|candidate| !subsumed_by_longer_compound(candidate, &compound_candidates))
        .filter_map(|candidate| {
            candidate
                .numeral_phrase
                .governing_component()
                .map(|component| (component.token_index, candidate.group.end_token))
        })
        .collect();

    let simple_candidates = numeral_governed_nominal_group_candidates(tokens, 3)
        .into_iter()
        .filter(|candidate| {
            nominal_group_roles_have_possible_analyses(&candidate.group, analyses_for_token)
                && analyses_may_govern_quantity(&analyses_for_token(candidate.governor_token))
        })
        .collect::<Vec<_>>();
    for candidate in simple_candidates.iter().filter(|candidate| {
        !simple_candidates.iter().any(|other| {
            other.governor_token == candidate.governor_token
                && other.group.end_token > candidate.group.end_token
        })
    }) {
        let left_index = candidate.governor_token;
        let right_index = candidate.group.end_token;
        if subsumed_pairs.contains(&(left_index, right_index)) {
            continue;
        }
        let left_analyses = project_numeral_analyses(analyses_for_token(left_index));
        let right_analyses = project_quantified_noun_analyses(
            &candidate.group.head,
            analyses_for_token(right_index),
        );
        let constraint = MorphosyntacticConstraint::Quantity(crate::morph::numeral_noun_agreement_check(
            &left_analyses,
            &right_analyses,
        ));
        relations.push(morphosyntactic_relation(
            MorphosyntacticRelationKind::NumeralCaseNumberGovernment,
            MorphosyntacticRole::Quantifier,
            left_index,
            candidate.governor.clone(),
            left_analyses,
            MorphosyntacticRole::QuantifiedHead,
            right_index,
            candidate.group.head.clone(),
            right_analyses,
            candidate.span,
            candidate.confidence,
            candidate.blockers.clone(),
            constraint,
        ));
    }

    for candidate in &compound_candidates {
        if subsumed_by_longer_compound(candidate, &compound_candidates) {
            continue;
        }
        let Some(governing_component) = candidate.numeral_phrase.governing_component() else {
            continue;
        };
        let left_index = governing_component.token_index;
        let right_index = candidate.group.end_token;
        let left_analyses = project_numeral_analyses(analyses_for_token(left_index));
        let right_analyses = project_quantified_noun_analyses(
            &candidate.group.head,
            analyses_for_token(right_index),
        );
        let constraint = MorphosyntacticConstraint::Quantity(crate::morph::numeral_noun_agreement_check(
            &left_analyses,
            &right_analyses,
        ));
        relations.push(morphosyntactic_relation(
            MorphosyntacticRelationKind::NumeralCaseNumberGovernment,
            MorphosyntacticRole::Quantifier,
            left_index,
            governing_component.token.clone(),
            left_analyses,
            MorphosyntacticRole::QuantifiedHead,
            right_index,
            candidate.group.head.clone(),
            right_analyses,
            candidate.span,
            candidate.confidence,
            candidate.blockers.clone(),
            constraint,
        ));
    }

    relations
}

fn attributive_context_is_safe(
    tokens: &[Token<'_>],
    modifier_index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let Some(previous_index) = previous_non_space_token(tokens, modifier_index) else {
        return true;
    };
    let previous = &tokens[previous_index];
    if previous.kind == TokenKind::Number {
        return false;
    }
    if previous.kind != TokenKind::Word {
        return true;
    }
    if is_coordination_conjunction(previous.text)
        || analyses_for_token(previous_index)
            .iter()
            .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Numeral)
    {
        return false;
    }

    !attributive_modifier_agrees_with_nominal(
        &analyses_for_token(modifier_index),
        &analyses_for_token(previous_index),
    )
}

fn attributive_relation_has_competing_right_head(
    tokens: &[Token<'_>],
    adjacent_head_index: usize,
    modifier_analyses: &[crate::morph::MorphAnalysis],
    adjacent_head_analyses: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    if !adjacent_head_analyses
        .iter()
        .any(|analysis| analysis.features.case == Some(crate::morph::Case::Genitive))
    {
        return false;
    }
    let Some(later_head_index) = following_word_after_plain_gap(tokens, adjacent_head_index) else {
        return false;
    };
    attributive_modifier_agrees_with_nominal(
        modifier_analyses,
        &analyses_for_token(later_head_index),
    )
}

fn attributive_relation_has_unresolved_proper_name_inflection(
    head: &Token<'_>,
    modifier_analyses: &[crate::morph::MorphAnalysis],
    head_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    let head_is_proper_oblique_singular = head.text.chars().next().is_some_and(char::is_uppercase)
        && !head_analyses.is_empty()
        && head_analyses.iter().all(|analysis| {
            analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::ProperName)
                && analysis.features.number == Some(crate::morph::Number::Singular)
                && matches!(
                    analysis.features.case,
                    Some(
                        crate::morph::Case::Genitive
                            | crate::morph::Case::Dative
                            | crate::morph::Case::Instrumental
                            | crate::morph::Case::Prepositional
                            | crate::morph::Case::Locative
                            | crate::morph::Case::Partitive
                    )
                )
        });
    let modifier_can_be_direct_plural = modifier_analyses.iter().any(|analysis| {
        analysis.features.number == Some(crate::morph::Number::Plural)
            && matches!(
                analysis.features.case,
                Some(crate::morph::Case::Nominative | crate::morph::Case::Accusative)
            )
    });
    head_is_proper_oblique_singular && modifier_can_be_direct_plural
}

fn attributive_relation_has_competing_nonmodifier_role(
    tokens: &[Token<'_>],
    modifier_index: usize,
    head_index: usize,
    modifier: &Token<'_>,
    modifier_analyses: &[crate::morph::MorphAnalysis],
    head_analyses: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let agreement = agreement_check_for_analyses(
        crate::morph::AgreementRelationKind::AdjectiveNoun,
        modifier_analyses,
        head_analyses,
    );
    if agreement.compatibility != crate::morph::MorphCompatibility::Incompatible {
        return false;
    }

    modifier_readings_are_substantivized(modifier_analyses)
        || pronominal_plural_can_stand_before_proper_name(
            modifier_analyses,
            head_analyses,
        )
        || attributive_relation_is_predicative_instrumental(
            tokens,
            modifier_index,
            head_index,
            modifier_analyses,
            head_analyses,
            analyses_for_token,
        )
        || capitalized_adjective_can_be_object_before_postposed_subject(
            tokens,
            modifier_index,
            modifier,
            modifier_analyses,
            head_analyses,
            analyses_for_token,
        )
}

fn modifier_readings_are_substantivized(
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    !analyses.is_empty()
        && analyses
            .iter()
            .all(|analysis| analysis.features.normalized_tags.contains("subx"))
}

fn pronominal_plural_can_stand_before_proper_name(
    modifier_analyses: &[crate::morph::MorphAnalysis],
    head_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    let modifier_is_direct_plural_pronominal = modifier_analyses.iter().any(|analysis| {
        analysis.features.normalized_tags.contains("apro")
            && analysis.features.number == Some(crate::morph::Number::Plural)
            && matches!(
                analysis.features.case,
                Some(crate::morph::Case::Nominative | crate::morph::Case::Accusative)
            )
    });
    let head_is_singular_proper_name = !head_analyses.is_empty()
        && head_analyses.iter().all(|analysis| {
            analysis.features.number == Some(crate::morph::Number::Singular)
                && analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::ProperName)
        });
    modifier_is_direct_plural_pronominal && head_is_singular_proper_name
}

fn attributive_relation_is_predicative_instrumental(
    tokens: &[Token<'_>],
    modifier_index: usize,
    head_index: usize,
    modifier_analyses: &[crate::morph::MorphAnalysis],
    head_analyses: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let modifier_has_instrumental = modifier_analyses.iter().any(|analysis| {
        analysis.features.case == Some(crate::morph::Case::Instrumental)
    });
    let head_is_nominative = !head_analyses.is_empty()
        && head_analyses.iter().all(|analysis| {
            analysis.features.case == Some(crate::morph::Case::Nominative)
        });
    if !modifier_has_instrumental || !head_is_nominative {
        return false;
    }

    let predicate_before = previous_word_token(tokens, modifier_index)
        .is_some_and(|predicate_index| {
            readings_prove_predicate_role(&analyses_for_token(predicate_index))
        });
    let predicate_after = following_word_after_plain_gap(tokens, head_index)
        .is_some_and(|predicate_index| {
            readings_prove_predicate_role(&analyses_for_token(predicate_index))
        });
    predicate_before || predicate_after
}

fn capitalized_adjective_can_be_object_before_postposed_subject(
    tokens: &[Token<'_>],
    modifier_index: usize,
    modifier: &Token<'_>,
    modifier_analyses: &[crate::morph::MorphAnalysis],
    head_analyses: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let modifier_is_capitalized_accusative = modifier
        .text
        .chars()
        .next()
        .is_some_and(char::is_uppercase)
        && modifier_analyses.iter().any(|analysis| {
            analysis.features.case == Some(crate::morph::Case::Accusative)
        });
    let head_is_nominative = !head_analyses.is_empty()
        && head_analyses.iter().all(|analysis| {
            analysis.features.case == Some(crate::morph::Case::Nominative)
        });
    if !modifier_is_capitalized_accusative || !head_is_nominative {
        return false;
    }

    previous_word_token(tokens, modifier_index).is_some_and(|predicate_index| {
        let predicate_analyses = analyses_for_token(predicate_index);
        readings_prove_predicate_role(&predicate_analyses)
            && predicate_analyses.iter().any(|analysis| {
                analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::Transitive)
            })
    })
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

fn project_proven_attributive_modifier_analyses(
    token: &Token<'_>,
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    let analyses = prefer_common_readings_for_lowercase(token, analyses);
    if analyses.is_empty() || !analyses.iter().all(analysis_can_be_attributive_modifier) {
        return Vec::new();
    }
    analyses
}

fn project_proven_attributive_head_analyses(
    token: &Token<'_>,
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    let analyses = prefer_common_readings_for_lowercase(token, analyses);
    if analyses.is_empty()
        || !analyses
            .iter()
            .all(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
    {
        return Vec::new();
    }
    analyses
}

fn analysis_can_be_attributive_modifier(analysis: &crate::morph::MorphAnalysis) -> bool {
    analysis.pos == crate::morph::PartOfSpeech::Adjective
        && analysis.features.adjective_form != Some(crate::morph::AdjectiveForm::Short)
        && !analysis.features.normalized_tags.contains("adjs")
        && !analysis_is_unproven_relative_pronoun(analysis)
}

fn analysis_is_unproven_relative_pronoun(analysis: &crate::morph::MorphAnalysis) -> bool {
    lower_ru(&analysis.lemma) == "который"
        && (analysis.features.normalized_tags.contains("apro")
            || analysis.features.normalized_tags.contains("subx")
            || analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::Relative))
}

fn project_preposition_head_analyses(
    token: &Token<'_>,
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    prefer_common_readings_for_lowercase(
        token,
        analyses
            .into_iter()
            .filter(|analysis| {
                analysis.features.case.is_some()
                    && matches!(
                        analysis.pos,
                        crate::morph::PartOfSpeech::Noun
                            | crate::morph::PartOfSpeech::Pronoun
                            | crate::morph::PartOfSpeech::Numeral
                            | crate::morph::PartOfSpeech::Adjective
                            | crate::morph::PartOfSpeech::Participle
                    )
            })
            .collect(),
    )
}

fn preposition_head_has_unresolved_name_inflection(
    token: &Token<'_>,
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    let starts_uppercase = token.text.chars().next().is_some_and(char::is_uppercase);
    let proper_name_only = !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::ProperName)
        });
    starts_uppercase || proper_name_only
}

fn project_quantified_noun_analyses(
    token: &Token<'_>,
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    prefer_common_readings_for_lowercase(
        token,
        analyses
            .into_iter()
            .filter(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
            .collect(),
    )
}

fn adjacent_subject_context_is_safe(
    tokens: &[Token<'_>],
    subject_index: usize,
    predicate_index: usize,
    subject_readings: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    if subject_candidate_is_final_member_of_nominal_list(
        tokens,
        subject_index,
        predicate_index,
        analyses_for_token,
    ) {
        return false;
    }

    if subject_candidate_has_competing_nominal_structure(
        tokens,
        subject_index,
        predicate_index,
        subject_readings,
        analyses_for_token,
    ) {
        return false;
    }
    let Some(previous_index) = previous_non_space_token(tokens, subject_index) else {
        return true;
    };
    let previous = &tokens[previous_index];
    if previous.kind == TokenKind::Word
        && (is_coordination_conjunction(previous.text)
            || crate::morph::is_known_russian_preposition(previous.text))
    {
        return false;
    }

    let subject_is_proper = subject_readings.iter().any(|analysis| {
        analysis
            .features
            .grammemes
            .contains(&crate::morph::Grammeme::ProperName)
    });
    if !subject_is_proper {
        return true;
    }
    previous_word_token(tokens, subject_index).is_none_or(|previous_word_index| {
        !only_whitespace_between(tokens, previous_word_index, subject_index)
            || !analyses_for_token(previous_word_index).iter().any(|analysis| {
                analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::ProperName)
            })
    })
}

fn subject_candidate_has_competing_nominal_structure(
    tokens: &[Token<'_>],
    subject_index: usize,
    predicate_index: usize,
    subject_readings: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    subject_is_reciprocal_group_head(
        tokens,
        subject_index,
        predicate_index,
        subject_readings,
        analyses_for_token,
    ) || subject_is_appositive_name_tail(
        tokens,
        subject_index,
        subject_readings,
        analyses_for_token,
    ) || subject_has_unknown_capitalized_name_part(
        tokens,
        subject_index,
        predicate_index,
        subject_readings,
        analyses_for_token,
    )
}

fn subject_is_reciprocal_group_head(
    tokens: &[Token<'_>],
    subject_index: usize,
    predicate_index: usize,
    subject_readings: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    if !subject_readings
        .iter()
        .any(|analysis| morph_lookup_key(&analysis.lemma) == "друг")
    {
        return false;
    }
    let Some(next_index) = next_word_token(tokens, subject_index) else {
        return false;
    };
    if next_index >= predicate_index || !only_whitespace_between(tokens, subject_index, next_index) {
        return false;
    }
    analyses_for_token(next_index).iter().any(|analysis| {
        morph_lookup_key(&analysis.lemma) == "друг"
            && matches!(analysis.features.case, Some(case) if case != crate::morph::Case::Nominative)
    })
}

fn subject_is_appositive_name_tail(
    tokens: &[Token<'_>],
    subject_index: usize,
    subject_readings: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let subject_looks_named = token_is_uppercase_abbreviation(&tokens[subject_index])
        || subject_readings.iter().any(|analysis| {
            analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::ProperName)
        });
    if !subject_looks_named {
        return false;
    }
    let Some(previous_index) = previous_word_token(tokens, subject_index) else {
        return false;
    };
    if !only_whitespace_between(tokens, previous_index, subject_index) {
        return false;
    }
    let previous_readings = analyses_for_token(previous_index);
    !previous_readings.is_empty()
        && previous_readings.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Noun
                && analysis.features.case == Some(crate::morph::Case::Nominative)
                && !analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::ProperName)
        })
}

fn subject_has_unknown_capitalized_name_part(
    tokens: &[Token<'_>],
    subject_index: usize,
    predicate_index: usize,
    subject_readings: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let subject_is_proper = subject_readings.iter().any(|analysis| {
        analysis
            .features
            .grammemes
            .contains(&crate::morph::Grammeme::ProperName)
    });
    subject_is_proper
        && tokens[subject_index + 1..predicate_index]
            .iter()
            .enumerate()
            .any(|(offset, token)| {
                let token_index = subject_index + 1 + offset;
                token.kind == TokenKind::Word
                    && token.text.chars().next().is_some_and(char::is_uppercase)
                    && analyses_for_token(token_index).is_empty()
            })
}

fn token_is_uppercase_abbreviation(token: &Token<'_>) -> bool {
    let letters = token
        .text
        .chars()
        .filter(|character| character.is_alphabetic())
        .collect::<Vec<_>>();
    letters.len() >= 2 && letters.iter().all(|character| character.is_uppercase())
}

fn readings_prove_nominative_subject(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    let subject_readings = analyses
        .iter()
        .filter(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Noun
                    | crate::morph::PartOfSpeech::Pronoun
                    | crate::morph::PartOfSpeech::Numeral
            )
        })
        .collect::<Vec<_>>();
    !subject_readings.is_empty()
        && subject_readings.iter().all(|analysis| {
            analysis.features.case == Some(crate::morph::Case::Nominative)
        })
}

fn project_subject_analyses(
    token: &Token<'_>,
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    prefer_common_readings_for_lowercase(
        token,
        analyses.into_iter().filter(is_subject_analysis).collect(),
    )
}

fn readings_prove_predicate_role(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            is_predicate_analysis(analysis)
                && analysis.features.mood != Some(crate::morph::Mood::Imperative)
        })
}

fn project_predicate_analyses(
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    analyses.into_iter().filter(is_predicate_analysis).collect()
}

fn project_numeral_analyses(
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    analyses
        .into_iter()
        .filter(|analysis| analysis.pos == crate::morph::PartOfSpeech::Numeral)
        .collect()
}

fn prefer_common_readings_for_lowercase(
    token: &Token<'_>,
    mut analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    let starts_lowercase = token.text.chars().next().is_some_and(char::is_lowercase);
    let has_common = analyses.iter().any(|analysis| {
        !analysis
            .features
            .grammemes
            .contains(&crate::morph::Grammeme::ProperName)
    });
    if starts_lowercase && has_common {
        analyses.retain(|analysis| {
            !analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::ProperName)
        });
    }
    analyses
}

fn analyses_may_govern_quantity(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    analyses
        .iter()
        .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Numeral)
}

#[allow(clippy::too_many_arguments)]
fn morphosyntactic_relation<'a>(
    kind: MorphosyntacticRelationKind,
    governor_role: MorphosyntacticRole,
    governor_index: usize,
    governor_token: Token<'a>,
    governor_analyses: Vec<crate::morph::MorphAnalysis>,
    dependent_role: MorphosyntacticRole,
    dependent_index: usize,
    dependent_token: Token<'a>,
    dependent_analyses: Vec<crate::morph::MorphAnalysis>,
    span: Span,
    confidence: SyntaxConfidence,
    blockers: Vec<SyntaxRelationBlocker>,
    constraint: MorphosyntacticConstraint,
) -> MorphosyntacticRelation<'a> {
    MorphosyntacticRelation {
        kind,
        governor: MorphosyntacticTerm {
            token_index: governor_index,
            token: governor_token,
            role: governor_role,
            analyses: governor_analyses,
        },
        dependent: MorphosyntacticTerm {
            token_index: dependent_index,
            token: dependent_token,
            role: dependent_role,
            analyses: dependent_analyses,
        },
        span,
        confidence: downgrade_confidence_for_unknown_constraint(confidence, &constraint),
        blockers,
        constraint,
    }
}

fn downgrade_confidence_for_unknown_constraint(
    confidence: SyntaxConfidence,
    constraint: &MorphosyntacticConstraint,
) -> SyntaxConfidence {
    if matches!(constraint.compatibility(), crate::morph::MorphCompatibility::Unknown)
        && confidence.is_actionable()
    {
        SyntaxConfidence::Weak
    } else {
        confidence
    }
}

fn token_index_by_span(tokens: &[Token<'_>], span: Span) -> Option<usize> {
    tokens.iter().position(|token| token.span == span)
}

fn dedup_relations(relations: &mut Vec<MorphosyntacticRelation<'_>>) {
    let mut seen = BTreeSet::new();
    relations.retain(|relation| {
        seen.insert((
            relation.kind,
            relation.governor.token.span.start,
            relation.governor.token.span.end,
            relation.dependent.token.span.start,
            relation.dependent.token.span.end,
            relation.span.start,
            relation.span.end,
        ))
    });
}

fn subsumed_by_longer_compound<'a>(
    candidate: &QuantifiedNominalGroupCandidate<'a>,
    all: &[QuantifiedNominalGroupCandidate<'a>],
) -> bool {
    all.iter().any(|other| {
        let longer_numeral_same_group = other.numeral_phrase.components.len()
            > candidate.numeral_phrase.components.len()
            && other.numeral_phrase.start_token <= candidate.numeral_phrase.start_token
            && other.numeral_phrase.end_token >= candidate.numeral_phrase.end_token
            && other.group.end_token == candidate.group.end_token;
        let same_numeral_longer_group = other.numeral_phrase.start_token
            == candidate.numeral_phrase.start_token
            && other.numeral_phrase.end_token == candidate.numeral_phrase.end_token
            && other.group.end_token > candidate.group.end_token;
        longer_numeral_same_group || same_numeral_longer_group
    })
}
