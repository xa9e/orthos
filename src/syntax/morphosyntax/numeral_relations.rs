fn numeral_government_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
    analyses_for_surface: &impl Fn(&str) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut relations = Vec::new();

    let compound_candidates = compound_numeral_nominal_group_candidates(tokens, 3, 3)
        .into_iter()
        .filter(|candidate| candidate.is_actionable())
        .filter(|candidate| {
            nominal_group_roles_have_possible_analyses(&candidate.group, analyses_for_token)
        })
        .filter_map(|mut candidate| {
            // Structural candidates are deliberately permissive. Require a
            // dictionary-backed class sequence before owning the whole phrase.
            for component in &mut candidate.numeral_phrase.components {
                let (class, _) = compound_component_readings(
                    component.token.text,
                    analyses_for_token(component.token_index.get()),
                )?;
                component.component_class = class;
            }
            candidate.numeral_phrase.components.windows(2).all(|pair| {
                numeral_component_classes_can_compose(pair[0].component_class, pair[1].component_class)
            }).then_some(candidate)
        })
        .collect::<Vec<_>>();
    let subsumed_pairs: BTreeSet<(usize, usize)> = compound_candidates
        .iter()
        .filter(|candidate| !subsumed_by_longer_compound(candidate, &compound_candidates))
        .flat_map(|candidate| {
            candidate.numeral_phrase.components.iter().map(move |component| {
                (component.token_index.get(), candidate.group.end_token())
            })
        })
        .collect();

    let simple_candidates = numeral_governed_nominal_group_candidates(tokens, 3)
        .into_iter()
        .filter(|candidate| {
            nominal_group_roles_have_possible_analyses(&candidate.group, analyses_for_token)
                && analyses_may_govern_quantity(&analyses_for_token(candidate.governor_token.get()))
        })
        .collect::<Vec<_>>();
    for candidate in simple_candidates.iter().filter(|candidate| {
        !simple_candidates.iter().any(|other| {
            other.governor_token == candidate.governor_token
                && other.group.end_token() > candidate.group.end_token()
        })
    }) {
        let left_index = candidate.governor_token.get();
        let right_index = candidate.group.end_token();
        if subsumed_pairs.contains(&(left_index, right_index)) {
            continue;
        }
        let left_analyses = project_numeral_analyses(analyses_for_token(left_index));
        let right_analyses = project_quantified_noun_analyses(
            &candidate.group.head.token,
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
            candidate.group.head.token.clone(),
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
        let left_index = governing_component.token_index.get();
        let right_index = candidate.group.end_token();
        let Some((_, left_analyses)) = compound_component_readings(governing_component.token.text, analyses_for_token(left_index)) else {
            continue;
        };
        let right_analyses = project_quantified_noun_analyses(
            &candidate.group.head.token,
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
            candidate.group.head.token.clone(),
            right_analyses,
            candidate.span,
            candidate.confidence,
            candidate.blockers.clone(),
            constraint,
        ));
    }

    let range_candidates = bounded_numeral_range_nominal_group_candidates(tokens, 3)
        .into_iter()
        .filter(|candidate| candidate.is_actionable())
        .filter(|candidate| {
            nominal_group_roles_have_possible_analyses(&candidate.group, analyses_for_token)
        })
        .filter(|candidate| {
            !bounded_range_has_numeral_left_extension(candidate, tokens, analyses_for_token)
        })
        .collect::<Vec<_>>();

    for candidate in range_candidates.iter().filter(|candidate| {
        !range_candidates.iter().any(|other| {
            other.range_token_index == candidate.range_token_index
                && other.group.end_token() > candidate.group.end_token()
        })
    }) {
        let Some(lower_analyses) = bounded_cardinal_range_endpoint_analyses(
            analyses_for_surface(candidate.lower.token.text),
        ) else {
            continue;
        };
        let Some(upper_analyses) = bounded_cardinal_range_endpoint_analyses(
            analyses_for_surface(candidate.upper.token.text),
        ) else {
            continue;
        };
        if !numeral_range_endpoint_cases_overlap(&lower_analyses, &upper_analyses) {
            continue;
        }

        let left_index = candidate.range_token_index.get();
        let right_index = candidate.group.end_token();
        let right_analyses = project_quantified_noun_analyses(
            &candidate.group.head.token,
            analyses_for_token(right_index),
        );
        let constraint = MorphosyntacticConstraint::Quantity(crate::morph::numeral_noun_agreement_check(
            &upper_analyses,
            &right_analyses,
        ));
        relations.push(morphosyntactic_relation(
            MorphosyntacticRelationKind::NumeralCaseNumberGovernment,
            MorphosyntacticRole::Quantifier,
            left_index,
            candidate.upper.token.clone(),
            upper_analyses,
            MorphosyntacticRole::QuantifiedHead,
            right_index,
            candidate.group.head.token.clone(),
            right_analyses,
            candidate.span,
            candidate.confidence,
            candidate.blockers.clone(),
            constraint,
        ));
    }

    relations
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


fn bounded_cardinal_range_endpoint_analyses(
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Option<Vec<crate::morph::MorphAnalysis>> {
    let analyses = prefer_specific_inflection_analyses(crate::morph::prefer_project_analyses(analyses));
    if analyses.is_empty()
        || analyses
            .iter()
            .any(|analysis| analysis.pos != crate::morph::PartOfSpeech::Numeral)
        || analyses.iter().any(|analysis| {
            !matches!(
                crate::morph::numeral_government_class(analysis),
                crate::morph::NumeralGovernmentClass::One
                    | crate::morph::NumeralGovernmentClass::Paucal
                    | crate::morph::NumeralGovernmentClass::Many
            )
        })
    {
        return None;
    }
    Some(analyses)
}

fn numeral_range_endpoint_cases_overlap(
    lower: &[crate::morph::MorphAnalysis],
    upper: &[crate::morph::MorphAnalysis],
) -> bool {
    let lower_cases = lower
        .iter()
        .filter_map(|analysis| analysis.features.case)
        .collect::<BTreeSet<_>>();
    !lower_cases.is_empty()
        && upper
            .iter()
            .filter_map(|analysis| analysis.features.case)
            .any(|case| lower_cases.contains(&case))
}

fn bounded_range_has_numeral_left_extension(
    candidate: &BoundedNumeralRangeCandidate<'_>,
    tokens: &[Token<'_>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let range_index = candidate.range_token_index.get();
    if range_index < 2 {
        return false;
    }
    let gap = &tokens[range_index - 1];
    let previous = &tokens[range_index - 2];
    gap.kind == TokenKind::Whitespace
        && !gap.text.contains(['\n', '\r'])
        && previous.kind == TokenKind::Word
        && analyses_may_govern_quantity(&analyses_for_token(range_index - 2))
}

fn analyses_may_govern_quantity(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    analyses
        .iter()
        .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Numeral)
}
