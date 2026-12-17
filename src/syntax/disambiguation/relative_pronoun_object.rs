/// Use the very same role decision as the clause layer. A reliable
/// transitive predicate alone does not prove that the relative is its
/// accusative object. In particular the verb may license a different case.
fn apply_relative_pronoun_projection(
    tokens: &[Token<'_>],
    readings: &mut [Vec<crate::morph::MorphAnalysis>],
    verbs: &crate::morph::VerbGovernmentRegistry,
    trace: &mut DisambiguationTrace,
) {
    use crate::morph::Case;
    for relative_idx in 0..tokens.len() {
        if tokens[relative_idx].kind != TokenKind::Word
            || readings[relative_idx].len() < 2
            || !readings[relative_idx]
                .iter()
                .any(is_relative_pronoun_reading)
        {
            continue;
        }
        let Some(predicate_idx) = relative_projection_predicate(tokens, readings, relative_idx)
        else {
            continue;
        };
        let role = local_relative_pronoun_role(
            tokens,
            relative_idx,
            predicate_idx,
            &readings[predicate_idx],
            |i| readings[i].as_slice(),
            verbs,
        );
        let (case, constraint, explanation) = match role {
            RelativePronounClauseRole::Subject => (
                Case::Nominative,
                DisambiguationConstraint::RelativePronounSubjectProjection,
                "non-nominative relative-pronoun reading cannot fill the proven subject slot before an intransitive predicate",
            ),
            RelativePronounClauseRole::DirectObject => (
                Case::Accusative,
                DisambiguationConstraint::RelativePronounObjectProjection,
                "non-accusative relative-pronoun reading cannot fill the direct-object slot once a separate nominative subject is proven",
            ),
            _ => continue,
        };

        // A real error must stay visible; an unrelated homonym surviving
        // remove_readings is not evidence that the expected form exists.
        if !readings[relative_idx].iter().any(|analysis| {
            is_relative_pronoun_reading(analysis)
                && analysis.features.case == Some(case)
                && (case != Case::Nominative
                    || readings[predicate_idx].iter().any(|predicate| {
                        relative_subject_predicate_features_are_compatible(analysis, predicate)
                    }))
        }) {
            continue;
        }
        remove_readings(
            readings,
            relative_idx,
            tokens,
            trace,
            constraint,
            predicate_idx,
            |analysis| {
                is_relative_pronoun_reading(analysis) && analysis.features.case != Some(case)
            },
            |_| explanation.to_owned(),
        );
    }
}

/// Never skip an intervening predicate in search of a transitive one.
fn relative_projection_predicate(
    tokens: &[Token<'_>],
    readings: &[Vec<crate::morph::MorphAnalysis>],
    relative_idx: usize,
) -> Option<usize> {
    tokens
        .iter()
        .enumerate()
        .skip(relative_idx + 1)
        .take_while(|(_, token)| !relative_role_boundary(token))
        .filter(|(_, token)| token.kind == TokenKind::Word)
        .take(5)
        .find_map(|(index, _)| analyses_prove_predicate(&readings[index]).then_some(index))
}
