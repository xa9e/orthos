fn relative_pronoun_antecedent_replacement(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> Option<String> {
    let expected_number = unique_value(edge.right.analyses.iter().map(|analysis| analysis.features.number))?;
    let expected_gender = match expected_number {
        crate::morph::Number::Singular => {
            Some(unique_value(edge.right.analyses.iter().map(|analysis| analysis.features.gender))?)
        }
        crate::morph::Number::Plural => None,
    };
    let observed_cases = edge
        .left
        .analyses
        .iter()
        .filter_map(|analysis| analysis.features.case)
        .collect::<BTreeSet<_>>();
    if observed_cases.is_empty() {
        return None;
    }
    let observed = edge.left.analyses.iter().find(|analysis| {
        analysis.lemma == "который" && analysis.pos.can_modify_noun()
    })?;
    let expected_animacy = unique_optional_value(
        edge.right
            .analyses
            .iter()
            .map(|analysis| analysis.features.animacy),
    )
    .flatten();
    let mut candidates = BTreeSet::new();
    for candidate in ctx.morph.analyses_for_lemma(&observed.lemma) {
        if candidate.lemma != observed.lemma
            || !candidate.pos.can_modify_noun()
            || candidate
                .features
                .case
                .is_none_or(|case| !observed_cases.contains(&case))
            || candidate.features.number != Some(expected_number)
            || expected_gender.is_some_and(|gender| candidate.features.gender != Some(gender))
            || (candidate.features.case == Some(crate::morph::Case::Accusative)
                && (expected_number == crate::morph::Number::Plural
                    || expected_gender == Some(crate::morph::Gender::Masculine))
                && expected_animacy
                    .is_some_and(|animacy| candidate.features.animacy != Some(animacy)))
            || !same_dictionary_ref_for_agreement(
                candidate.lemma_id.as_ref(),
                observed.lemma_id.as_ref(),
            )
            || !same_dictionary_ref_for_agreement(
                candidate.paradigm_id.as_ref(),
                observed.paradigm_id.as_ref(),
            )
            || lower_ru(&candidate.form) == lower_ru(edge.left.token.text)
        {
            continue;
        }
        candidates.insert(match_case(edge.left.token.text, &candidate.form));
    }
    if candidates.len() != 1 {
        return None;
    }
    Some(replace_token_inside_span(
        ctx.text,
        edge.span,
        edge.left.token.span,
        &candidates.into_iter().next()?,
    ))
}

fn unique_optional_value<T>(values: impl Iterator<Item = Option<T>>) -> Option<Option<T>>
where
    T: Copy + Eq,
{
    let mut found: Option<Option<T>> = None;
    for value in values {
        if let Some(existing) = found {
            if existing != value {
                return None;
            }
        } else {
            found = Some(value);
        }
    }
    found
}

fn relative_pronoun_role_case_replacement(
    ctx: &DetectorContext<'_>,
    clause: &crate::syntax::RelativeClauseCandidate<'_>,
    expected_case: crate::morph::Case,
) -> Option<String> {
    let expected_number = unique_value(
        clause
            .antecedent
            .analyses
            .iter()
            .map(|analysis| analysis.features.number),
    )?;
    let expected_gender = match expected_number {
        crate::morph::Number::Singular => Some(unique_value(
            clause
                .antecedent
                .analyses
                .iter()
                .map(|analysis| analysis.features.gender),
        )?),
        crate::morph::Number::Plural => None,
    };
    let expected_animacy = unique_optional_value(
        clause
            .antecedent
            .analyses
            .iter()
            .map(|analysis| analysis.features.animacy),
    )
    .flatten();
    let observed = clause
        .relative_pronoun
        .analyses
        .iter()
        .find(|analysis| analysis.lemma == "который" && analysis.pos.can_modify_noun())?;
    let mut candidates = BTreeSet::new();
    for candidate in ctx.morph.analyses_for_lemma(&observed.lemma) {
        if candidate.lemma != observed.lemma
            || !candidate.pos.can_modify_noun()
            || candidate.features.case != Some(expected_case)
            || candidate.features.number != Some(expected_number)
            || expected_gender.is_some_and(|gender| candidate.features.gender != Some(gender))
            || (expected_case == crate::morph::Case::Accusative
                && expected_animacy.is_some_and(|animacy| {
                    candidate
                        .features
                        .animacy
                        .is_some_and(|value| value != animacy)
                }))
            || !same_dictionary_ref_for_agreement(
                candidate.lemma_id.as_ref(),
                observed.lemma_id.as_ref(),
            )
            || !same_dictionary_ref_for_agreement(
                candidate.paradigm_id.as_ref(),
                observed.paradigm_id.as_ref(),
            )
            || lower_ru(&candidate.form) == lower_ru(clause.relative_pronoun.token.text)
        {
            continue;
        }
        candidates.insert(match_case(
            clause.relative_pronoun.token.text,
            &candidate.form,
        ));
    }
    (candidates.len() == 1).then(|| candidates.into_iter().next().unwrap())
}
