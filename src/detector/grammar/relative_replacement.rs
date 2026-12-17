// A declension gender is not a unique repair target for a common-gender
// antecedent, even when the case of который is independently proven.
fn fixed_relative_gender(analysis: &crate::morph::MorphAnalysis) -> Option<crate::morph::Gender> {
    if crate::morph::is_common_gender_person(analysis) {
        return None;
    }
    analysis.features.gender
}

fn relative_pronoun_antecedent_replacement(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> Option<String> {
    let expected_number = unique_value(edge.right.analyses.iter().map(|analysis| analysis.features.number))?;
    let expected_gender = match expected_number {
        crate::morph::Number::Singular => {
            Some(unique_value(edge.right.analyses.iter().map(fixed_relative_gender))?)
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
    let mut has_genitive_target = false;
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
        has_genitive_target |= candidate.features.case == Some(crate::morph::Case::Genitive);
        candidates.insert(match_case(edge.left.token.text, &candidate.form));
    }
    // An incomplete dictionary can leave a single accusative candidate
    // for a genitive/accusative homonym. A fronted nominal still needs a
    // supported genitive surface; absence of alternatives is not a proof.
    if candidates.len() != 1
        || (!has_genitive_target
            && observed_cases.contains(&crate::morph::Case::Genitive)
            && ctx.fact_store().fronted_relative_witness(edge.left.token_index.get()).is_some())
    {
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

/// A clause can establish case independently of attachment. Keep a
/// licensed plural rather than copying the number of the last noun. An
/// unresolved disjunction or mixed readings cannot authorize a rewrite.
/// Accusative animacy of a group is not proven by the final noun alone.
fn relative_role_target_number(
    ctx: &DetectorContext<'_>,
    clause: &crate::syntax::RelativeClauseCandidate<'_>,
    expected_case: crate::morph::Case,
) -> Option<crate::morph::Number> {
    use crate::morph::{Case, MorphCompatibility, Number};

    let pronoun = &clause.relative_pronoun.analyses;
    let antecedent = &clause.antecedent;
    if pronoun.iter().any(|a| a.features.number == Some(Number::Plural)) {
        match ctx
            .fact_store()
            .nominal_references()
            .plural_support(antecedent.token_index, &antecedent.analyses)
        {
            MorphCompatibility::Compatible => {
                return (expected_case != Case::Accusative
                    && pronoun.iter().all(|a| a.features.number == Some(Number::Plural)))
                    .then_some(Number::Plural);
            }
            MorphCompatibility::Unknown => return None,
            MorphCompatibility::Incompatible => {}
        }
    }
    unique_value(antecedent.analyses.iter().map(|a| a.features.number))
}

fn relative_pronoun_role_case_replacement(
    ctx: &DetectorContext<'_>,
    clause: &crate::syntax::RelativeClauseCandidate<'_>,
    expected_case: crate::morph::Case,
) -> Option<String> {
    let expected_number = relative_role_target_number(ctx, clause, expected_case)?;
    let expected_gender = match expected_number {
        crate::morph::Number::Singular => Some(unique_value(
            clause
                .antecedent
                .analyses
                .iter()
                .map(fixed_relative_gender),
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
