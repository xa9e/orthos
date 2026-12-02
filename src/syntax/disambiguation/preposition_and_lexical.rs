/// Prefer an ordinary noun reading over a homonymous proper-name reading
/// when the surface token itself starts with a lowercase letter.
fn apply_lowercase_common_noun_preference(
    tokens: &[Token<'_>],
    readings: &mut [Vec<crate::morph::MorphAnalysis>],
    trace: &mut DisambiguationTrace,
) {
    for token_index in 0..tokens.len() {
        let token = &tokens[token_index];
        if token.kind != TokenKind::Word
            || !token.text.chars().next().is_some_and(char::is_lowercase)
        {
            continue;
        }
        let has_common_noun = readings[token_index].iter().any(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Noun
                && !analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::ProperName)
        });
        if !has_common_noun {
            continue;
        }
        remove_readings(
            readings,
            token_index,
            tokens,
            trace,
            DisambiguationConstraint::LowercaseCommonNounPreference,
            token_index,
            |analysis| {
                analysis.pos == crate::morph::PartOfSpeech::Noun
                    && analysis
                        .features
                        .grammemes
                        .contains(&crate::morph::Grammeme::ProperName)
            },
            |_| "lowercase common-noun reading exists for the same surface form".to_owned(),
        );
    }
}

/// Both preposition-licensed constraints: verb exclusion and case government.
fn apply_preposition_constraints(
    tokens: &[Token<'_>],
    readings: &mut [Vec<crate::morph::MorphAnalysis>],
    prepositions: &crate::morph::PrepositionGovernmentRegistry,
    trace: &mut DisambiguationTrace,
) {
    for prep_idx in 0..tokens.len() {
        if is_postposed_temporal_spustya(tokens, prep_idx, &|index| readings[index].clone()) {
            continue;
        }
        let Some(next_idx) = adjacent_word_index(tokens, prep_idx) else {
            continue;
        };
        let Some(allowed_cases) = reliable_preposition_cases(
            tokens,
            readings,
            prepositions,
            prep_idx,
            next_idx,
        ) else {
            continue;
        };

        // A finite verb or gerund can never directly follow a preposition.
        remove_readings(
            readings,
            next_idx,
            tokens,
            trace,
            DisambiguationConstraint::PrepositionVerbExclusion,
            prep_idx,
            |analysis| {
                matches!(
                    analysis.pos,
                    crate::morph::PartOfSpeech::Verb | crate::morph::PartOfSpeech::Gerund
                )
            },
            |_| "finite verb or gerund reading directly after a preposition".to_owned(),
        );

        // A proven preposition restricts the case of the adjacent nominal.
        let prep_key = lower_ru(tokens[prep_idx].text);
        remove_readings(
            readings,
            next_idx,
            tokens,
            trace,
            DisambiguationConstraint::PrepositionCaseGovernment,
            prep_idx,
            |analysis| {
                analysis
                    .features
                    .case
                    .is_some_and(|case| !allowed_cases.iter().any(|&expected| crate::morph::government_case_is_allowed(expected, case)))
            },
            |analysis| {
                format!(
                    "case {:?} is not governed by preposition \u{ab}{}\u{bb}",
                    analysis.features.case, prep_key
                )
            },
        );
    }
}

/// Resolves a preposition licensing capability conservatively.
///
/// Unambiguous PREP morphology is sufficient. For a lexically known but
/// homonymous multi-letter surface (for example sentence-initial `Для`), we
/// additionally require a PREP reading and a following nominal/numeral reading
/// whose case is licensed by the registry. The one-letter `о` lacks a PREP
/// reading in the production OpenCorpora cache, so it is accepted by lexical
/// evidence only in lowercase context; sentence-initial `О` remains ambiguous.
fn reliable_preposition_cases(
    tokens: &[Token<'_>],
    readings: &[Vec<crate::morph::MorphAnalysis>],
    registry: &crate::morph::PrepositionGovernmentRegistry,
    prep_idx: usize,
    next_idx: usize,
) -> Option<BTreeSet<crate::morph::Case>> {
    let token = tokens.get(prep_idx)?;
    if token.kind != TokenKind::Word || readings.get(prep_idx)?.is_empty() {
        return None;
    }
    let key = lower_ru(token.text);
    let entries = registry.lookup(&key);
    if entries.is_empty() {
        return None;
    }
    let allowed_cases = entries
        .iter()
        .flat_map(|entry| entry.allowed_cases.iter().copied())
        .collect::<BTreeSet<_>>();
    if allowed_cases.is_empty() {
        return None;
    }

    let all_preposition = readings[prep_idx]
        .iter()
        .all(|analysis| analysis.pos == crate::morph::PartOfSpeech::Preposition);
    if all_preposition {
        return Some(allowed_cases);
    }

    let follower_supports_government = readings.get(next_idx)?.iter().any(|analysis| {
        matches!(
            analysis.pos,
            crate::morph::PartOfSpeech::Noun
                | crate::morph::PartOfSpeech::Pronoun
                | crate::morph::PartOfSpeech::Numeral
        ) && analysis.features.case.is_some_and(|case| {
            entries.iter().any(|entry| entry.allows_case(case))
        })
    });
    if !follower_supports_government {
        return None;
    }

    let has_preposition_reading = readings[prep_idx]
        .iter()
        .any(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Preposition
                && lower_ru(&analysis.lemma) == key
        });
    let is_lowercase_one_letter = key.chars().count() == 1
        && token.text.chars().next().is_some_and(char::is_lowercase);
    (has_preposition_reading || is_lowercase_one_letter).then_some(allowed_cases)
}
