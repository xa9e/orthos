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
                analyses_may_govern_quantity(&analyses_for_token(component.token_index.get()))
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
                .map(|component| (component.token_index.get(), candidate.group.end_token()))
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

fn analyses_may_govern_quantity(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    analyses
        .iter()
        .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Numeral)
}
