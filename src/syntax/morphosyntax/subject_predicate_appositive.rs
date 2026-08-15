fn appositive_technical_name_subject_predicate_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut relations = Vec::new();
    for start in 0..tokens.len().saturating_sub(4) {
        let [subject, first_gap, name, second_gap, predicate] = &tokens[start..start + 5] else {
            continue;
        };
        if subject.kind != TokenKind::Word
            || first_gap.kind != TokenKind::Whitespace
            || name.kind != TokenKind::Word
            || second_gap.kind != TokenKind::Whitespace
            || predicate.kind != TokenKind::Word
            || first_gap.text.contains(['\n', '\r'])
            || second_gap.text.contains(['\n', '\r'])
            || !crate::technical::is_known_technical_name_atom(name.text)
        {
            continue;
        }
        let subject_readings = crate::morph::prefer_project_analyses(analyses_for_token(start));
        let predicate_index = start + 4;
        let predicate_readings = crate::morph::prefer_project_analyses(analyses_for_token(predicate_index));
        if !readings_prove_nominative_subject(&subject_readings, &predicate_readings)
            || !adjacent_subject_context_is_safe(
                tokens,
                start,
                predicate_index,
                &subject_readings,
                analyses_for_token,
            )
        {
            continue;
        }
        let blockers = [first_gap.text, second_gap.text]
            .into_iter()
            .flat_map(whitespace_blockers)
            .collect::<Vec<_>>();
        let candidate = SyntaxRelationCandidate {
            kind: SyntaxRelationKind::SubjectPredicate,
            left: subject.clone(),
            right: predicate.clone(),
            span: Span::new(subject.span.start, predicate.span.end),
            confidence: confidence_from_blockers(&blockers),
            blockers,
        };
        if let Some(relation) = build_subject_predicate_relation(
            &candidate,
            start,
            subject.clone(),
            subject_readings,
            predicate_index,
            predicate.clone(),
            predicate_readings,
        ) {
            relations.push(relation);
        }
    }
    relations
}

fn subject_is_appositive_name_tail(
    tokens: &[Token<'_>],
    subject_index: usize,
    subject_readings: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let subject_looks_named = token_is_uppercase_abbreviation(&tokens[subject_index])
        || crate::technical::is_known_technical_name_atom(tokens[subject_index].text)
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
    readings_prove_appositive_head(&previous_readings)
}

fn readings_prove_appositive_head(readings: &[crate::morph::MorphAnalysis]) -> bool {
    !readings.is_empty()
        && readings.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Noun
                && !analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::ProperName)
                && matches!(
                    analysis.features.case,
                    Some(crate::morph::Case::Nominative)
                        | Some(crate::morph::Case::Accusative)
                )
                && (analysis.features.case != Some(crate::morph::Case::Accusative)
                    || analysis.features.animacy == Some(crate::morph::Animacy::Inanimate))
        })
        && readings
            .iter()
            .any(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative))
}

fn token_is_uppercase_abbreviation(token: &Token<'_>) -> bool {
    let letters = token
        .text
        .chars()
        .filter(|character| character.is_alphabetic())
        .collect::<Vec<_>>();
    letters.len() >= 2 && letters.iter().all(|character| character.is_uppercase())
}
