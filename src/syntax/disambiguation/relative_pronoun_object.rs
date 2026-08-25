fn apply_relative_pronoun_object_projection(
    tokens: &[Token<'_>],
    readings: &mut [Vec<crate::morph::MorphAnalysis>],
    trace: &mut DisambiguationTrace,
) {
    for relative_idx in 0..tokens.len() {
        if tokens[relative_idx].kind != TokenKind::Word
            || !readings[relative_idx].iter().any(is_relative_pronoun_reading)
            || relative_pronoun_is_preposition_governed(tokens, readings, relative_idx)
        {
            continue;
        }
        let Some(predicate_idx) = next_reliable_transitive_predicate(tokens, readings, relative_idx) else {
            continue;
        };
        if !relative_object_has_explicit_subject(tokens, readings, relative_idx, predicate_idx) {
            continue;
        }
        let accusative = readings[relative_idx]
            .iter()
            .filter(|analysis| {
                is_relative_pronoun_reading(analysis)
                    && analysis.features.case == Some(crate::morph::Case::Accusative)
            })
            .cloned()
            .collect::<Vec<_>>();
        if accusative.is_empty()
            || !readings[relative_idx].iter().any(|analysis| {
                is_relative_pronoun_reading(analysis)
                    && analysis.features.case != Some(crate::morph::Case::Accusative)
            })
        {
            continue;
        }
        remove_readings(
            readings,
            relative_idx,
            tokens,
            trace,
            DisambiguationConstraint::RelativePronounObjectProjection,
            predicate_idx,
            |analysis| {
                is_relative_pronoun_reading(analysis)
                    && analysis.features.case != Some(crate::morph::Case::Accusative)
            },
            |_| {
                "non-accusative relative-pronoun reading cannot fill the direct-object slot once a separate nominative subject is proven"
                    .to_owned()
            },
        );
    }
}

fn relative_pronoun_is_preposition_governed(
    tokens: &[Token<'_>],
    readings: &[Vec<crate::morph::MorphAnalysis>],
    relative_idx: usize,
) -> bool {
    previous_non_whitespace_index(tokens, relative_idx).is_some_and(|index| {
        tokens[index].kind == TokenKind::Word
            && (crate::morph::is_known_russian_preposition(tokens[index].text)
                || readings[index]
                    .iter()
                    .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Preposition))
    })
}

fn next_reliable_transitive_predicate(
    tokens: &[Token<'_>],
    readings: &[Vec<crate::morph::MorphAnalysis>],
    relative_idx: usize,
) -> Option<usize> {
    let mut words = 0usize;
    for index in relative_idx + 1..tokens.len() {
        if tokens[index].kind == TokenKind::Punctuation
            && tokens[index]
                .text
                .chars()
                .any(|ch| matches!(ch, ',' | ';' | ':' | '.' | '!' | '?' | '—'))
        {
            break;
        }
        if tokens[index].kind != TokenKind::Word {
            continue;
        }
        words += 1;
        if words > 5 {
            break;
        }
        let analyses = &readings[index];
        if relative_predicate_is_reliable_transitive(analyses) {
            return Some(index);
        }
    }
    None
}

fn relative_object_has_explicit_subject(
    tokens: &[Token<'_>],
    readings: &[Vec<crate::morph::MorphAnalysis>],
    relative_idx: usize,
    predicate_idx: usize,
) -> bool {
    let end = (predicate_idx + 6).min(tokens.len());
    for index in relative_idx + 1..end {
        if index == predicate_idx || tokens[index].kind != TokenKind::Word {
            continue;
        }
        if index > predicate_idx
            && tokens[predicate_idx + 1..index]
                .iter()
                .any(|token| {
                    token.kind == TokenKind::Punctuation
                        && token
                            .text
                            .chars()
                            .any(|ch| matches!(ch, ',' | ';' | ':' | '.' | '!' | '?' | '—'))
                })
        {
            break;
        }
        let subject = readings[index]
            .iter()
            .filter(|analysis| {
                matches!(
                    analysis.pos,
                    crate::morph::PartOfSpeech::Noun
                        | crate::morph::PartOfSpeech::Pronoun
                        | crate::morph::PartOfSpeech::Numeral
                ) && analysis.features.case == Some(crate::morph::Case::Nominative)
            })
            .cloned()
            .collect::<Vec<_>>();
        if subject.is_empty() {
            continue;
        }
        if crate::morph::subject_predicate_feature_unification(&subject, &readings[predicate_idx])
            .compatibility()
            == crate::morph::MorphCompatibility::Compatible
        {
            return true;
        }
    }
    false
}
