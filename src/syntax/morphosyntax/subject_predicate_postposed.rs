fn postposed_subject_predicate_relation<'a>(
    tokens: &[Token<'a>],
    candidate: &SyntaxRelationCandidate<'a>,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Option<MorphosyntacticRelation<'a>> {
    let predicate_index = token_index_by_span(tokens, candidate.left.span)?;
    let subject_index = token_index_by_span(tokens, candidate.right.span)?;
    let raw_subject_readings = analyses_for_token(subject_index);
    let raw_predicate_readings = analyses_for_token(predicate_index);
    let predicate_readings = project_postposed_predicate_analyses(raw_predicate_readings.clone())
        .or_else(|| {
            project_finite_copula_for_subject_context(
                raw_predicate_readings,
                &raw_subject_readings,
            )
        })?;
    let subject_readings = if predicate_is_finite_copula(&predicate_readings) {
        project_postposed_copula_subject_analyses(&candidate.right, raw_subject_readings)?
    } else {
        raw_subject_readings
    };
    if !readings_prove_simple_postposed_subject(&subject_readings, &predicate_readings)
        || !postposed_subject_context_is_safe(
            tokens,
            predicate_index,
            subject_index,
            analyses_for_token,
        )
    {
        return None;
    }
    build_subject_predicate_relation(
        candidate,
        subject_index,
        candidate.right.clone(),
        subject_readings,
        predicate_index,
        candidate.left.clone(),
        predicate_readings,
    )
}

fn readings_prove_simple_postposed_subject(
    analyses: &[crate::morph::MorphAnalysis],
    predicate_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    if analyses.is_empty()
        || analyses.iter().any(|analysis| {
            !matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Noun | crate::morph::PartOfSpeech::Pronoun
            )
        })
        || !readings_prove_nominative_subject(analyses, predicate_analyses)
    {
        return false;
    }

    let has_nominative = analyses
        .iter()
        .any(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative));
    let has_accusative = analyses
        .iter()
        .any(|analysis| analysis.features.case == Some(crate::morph::Case::Accusative));
    if !(has_nominative && has_accusative) {
        return true;
    }

    // A postverbal inanimate nom/acc form is also a plausible direct object.
    // The finite copula `быть` cannot license such a direct object, so its
    // postposed nominative reading is structurally stronger and may expose a
    // disagreement. Other predicates keep the conservative compatibility gate.
    if predicate_is_finite_copula(predicate_analyses) {
        return true;
    }
    analyses
        .iter()
        .filter(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative))
        .any(|subject| {
            predicate_analyses.iter().any(|predicate| {
                crate::morph::subject_predicate_compatibility(subject, predicate)
                    == crate::morph::MorphCompatibility::Compatible
            })
        })
}

fn project_postposed_predicate_analyses(
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Option<Vec<crate::morph::MorphAnalysis>> {
    if analyses.is_empty() || analyses.iter().any(|analysis| !is_predicate_analysis(analysis)) {
        return None;
    }
    let projected = analyses
        .into_iter()
        .filter(|analysis| analysis.features.mood != Some(crate::morph::Mood::Imperative))
        .collect::<Vec<_>>();
    (!projected.is_empty()).then_some(projected)
}

fn postposed_subject_context_is_safe(
    tokens: &[Token<'_>],
    predicate_index: usize,
    subject_index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let previous = previous_non_space_token(tokens, predicate_index);
    if previous.is_some_and(|index| {
        tokens[index].kind == TokenKind::Word
            && (crate::morph::is_known_russian_preposition(tokens[index].text)
                || (is_coordination_conjunction(tokens[index].text)
                    && !is_sentence_initial(tokens, index)))
    }) || preceding_word_can_fill_subject_role(
        tokens,
        predicate_index,
        analyses_for_token,
    ) {
        return false;
    }

    let Some(next_index) = next_word_token(tokens, subject_index) else {
        return true;
    };
    if !only_whitespace_between(tokens, subject_index, next_index) {
        return true;
    }
    let next_readings = analyses_for_token(next_index);
    if subject_is_appositive_name_tail(
        tokens,
        next_index,
        &next_readings,
        analyses_for_token,
    ) {
        return true;
    }
    if !next_readings.iter().any(|analysis| {
        matches!(
            analysis.pos,
            crate::morph::PartOfSpeech::Noun
                | crate::morph::PartOfSpeech::Pronoun
                | crate::morph::PartOfSpeech::Adjective
                | crate::morph::PartOfSpeech::Participle
        )
    }) {
        return true;
    }
    following_words_prove_new_forward_clause(tokens, next_index, analyses_for_token)
}

fn preceding_word_can_fill_subject_role(
    tokens: &[Token<'_>],
    predicate_index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let Some(subject_index) = previous_word_token(tokens, predicate_index) else {
        return false;
    };
    if !only_whitespace_between(tokens, subject_index, predicate_index) {
        return false;
    }
    if is_coordination_conjunction(tokens[subject_index].text)
        && is_sentence_initial(tokens, subject_index)
    {
        return false;
    }
    let predicate_readings =
        crate::morph::prefer_project_analyses(analyses_for_token(predicate_index));
    let subject_readings =
        crate::morph::prefer_project_analyses(analyses_for_token(subject_index));
    if readings_prove_nominative_subject(&subject_readings, &predicate_readings) {
        return true;
    }
    if !subject_readings.is_empty() {
        return false;
    }

    let token = &tokens[subject_index];
    let lower = lower_ru(token.text);
    if matches!(
        lower.as_str(),
        "что" | "чтобы" | "если" | "когда" | "пока" | "поскольку" | "хотя"
    ) {
        return false;
    }
    crate::technical::is_known_technical_name_atom(token.text)
        || token.text.chars().next().is_some_and(char::is_uppercase)
}

fn following_words_prove_new_forward_clause(
    tokens: &[Token<'_>],
    subject_index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let Some(predicate_index) = next_word_token(tokens, subject_index) else {
        return false;
    };
    if !only_whitespace_between(tokens, subject_index, predicate_index) {
        return false;
    }
    let subject_readings = crate::morph::prefer_project_analyses(analyses_for_token(subject_index));
    let predicate_readings = project_predicate_readings_for_explicit_pronoun_subject(
        &subject_readings,
        analyses_for_token(predicate_index),
    );
    readings_prove_nominative_subject(&subject_readings, &predicate_readings)
        && readings_prove_predicate_role(&predicate_readings)
}
