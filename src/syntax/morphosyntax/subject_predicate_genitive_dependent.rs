fn genitive_dependent_subject_predicate_relations<'a>(
    tokens: &[Token<'a>],
    existing_relations: &[MorphosyntacticRelation<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut out = Vec::new();
    for subject_index in 0..tokens.len() {
        if tokens[subject_index].kind != TokenKind::Word {
            continue;
        }
        let Some(dependent_index) = following_word_after_plain_gap(tokens, subject_index) else {
            continue;
        };
        let Some(predicate_index) = following_word_after_plain_gap(tokens, dependent_index) else {
            continue;
        };
        if existing_subject_predicate_relation(
            existing_relations,
            subject_index,
            predicate_index,
        ) {
            continue;
        }
        let blockers = merge_blockers(
            gap_blockers_after(tokens, subject_index),
            gap_blockers_after(tokens, dependent_index),
        );
        if !blockers.is_empty() {
            continue;
        }

        let subject_readings = project_subject_analyses(
            &tokens[subject_index],
            analyses_for_token(subject_index),
        );
        if subject_readings.is_empty()
            || !genitive_dependent_is_proven(
                &subject_readings,
                &analyses_for_token(dependent_index),
            )
        {
            continue;
        }
        let Some(predicate_readings) = project_finite_copula_for_subject_context(
            analyses_for_token(predicate_index),
            &subject_readings,
        ) else {
            continue;
        };
        if copula_is_followed_by_impersonal_predicative(
            tokens,
            predicate_index,
            analyses_for_token,
        ) || !readings_prove_nominative_subject(&subject_readings, &predicate_readings)
            || !genitive_dependent_subject_context_is_safe(
                tokens,
                subject_index,
                predicate_index,
                &subject_readings,
                analyses_for_token,
            )
        {
            continue;
        }

        let candidate = SyntaxRelationCandidate {
            kind: SyntaxRelationKind::SubjectPredicate,
            left: tokens[subject_index].clone(),
            right: tokens[predicate_index].clone(),
            span: Span::new(tokens[subject_index].span.start, tokens[predicate_index].span.end),
            confidence: SyntaxConfidence::Strong,
            blockers,
        };
        if let Some(relation) = build_subject_predicate_relation(
            &candidate,
            subject_index,
            tokens[subject_index].clone(),
            subject_readings,
            predicate_index,
            tokens[predicate_index].clone(),
            predicate_readings,
        ) {
            out.push(relation);
        }
    }
    out
}


fn copula_is_followed_by_impersonal_predicative(
    tokens: &[Token<'_>],
    predicate_index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let Some(next_index) = following_word_after_plain_gap(tokens, predicate_index) else {
        return false;
    };
    crate::morph::prefer_project_analyses(analyses_for_token(next_index))
        .iter()
        .any(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Predicative
                || analysis.features.normalized_tags.contains("prdx")
        })
}

fn genitive_dependent_is_proven(
    subject_readings: &[crate::morph::MorphAnalysis],
    dependent_readings: &[crate::morph::MorphAnalysis],
) -> bool {
    let dependent_readings = crate::morph::prefer_project_analyses(dependent_readings.to_vec());
    let has_genitive_nominal = dependent_readings.iter().any(|analysis| {
        matches!(
            analysis.pos,
            crate::morph::PartOfSpeech::Noun | crate::morph::PartOfSpeech::Pronoun
        ) && analysis.features.case == Some(crate::morph::Case::Genitive)
    });
    has_genitive_nominal
        && dependent_readings.iter().all(|analysis| {
            genitive_dependent_competing_reading_is_safe(subject_readings, analysis)
        })
}

fn genitive_dependent_competing_reading_is_safe(
    subject_readings: &[crate::morph::MorphAnalysis],
    analysis: &crate::morph::MorphAnalysis,
) -> bool {
    if matches!(
        analysis.pos,
        crate::morph::PartOfSpeech::Noun | crate::morph::PartOfSpeech::Pronoun
    ) {
        if analysis.features.case == Some(crate::morph::Case::Genitive) {
            return true;
        }
        if !matches!(
            analysis.features.case,
            Some(crate::morph::Case::Nominative | crate::morph::Case::Accusative)
        ) {
            return false;
        }
        let Some(number) = analysis.features.number else {
            return false;
        };
        return subject_readings
            .iter()
            .filter_map(|subject| subject.features.number)
            .all(|subject_number| subject_number != number);
    }

    if analysis.pos == crate::morph::PartOfSpeech::Adjective
        && analysis.features.adjective_form == Some(crate::morph::AdjectiveForm::Short)
    {
        return subject_readings.iter().all(|subject| {
            crate::morph::subject_predicate_agreement_check(subject, analysis).compatibility
                == crate::morph::MorphCompatibility::Incompatible
        });
    }
    false
}

fn genitive_dependent_subject_context_is_safe(
    tokens: &[Token<'_>],
    subject_index: usize,
    predicate_index: usize,
    subject_readings: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    if !adjacent_subject_context_is_safe(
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
    if tokens[previous_index].kind != TokenKind::Word {
        return true;
    }
    if crate::morph::is_known_russian_preposition(tokens[previous_index].text) {
        return false;
    }
    !is_coordination_conjunction(tokens[previous_index].text)
        || is_sentence_initial(tokens, previous_index)
}
