/// Resolves case homonymy licensed by a reliable short-adjective valency frame.
///
/// Direct frames may reach the nominal head through at most two proven full
/// modifiers. Prepositional frames additionally require the exact modeled
/// preposition immediately after the adjective. As with verb government, the
/// constraint only prunes when at least one licensed nominal reading exists;
/// otherwise a real grammar error is preserved for the detector. Nominative is
/// retained for direct frames because it may be a postverbal subject.
fn apply_adjective_case_government(
    tokens: &[Token<'_>],
    readings: &mut [Vec<crate::morph::MorphAnalysis>],
    registry: &crate::morph::AdjectiveGovernmentRegistry,
    trace: &mut DisambiguationTrace,
) {
    for adjective_idx in 0..tokens.len() {
        let entries = reliable_adjective_disambiguation_entries(&readings[adjective_idx], registry);
        if entries.is_empty() {
            continue;
        }

        for entry in entries {
            let Some(noun_idx) = adjective_governed_nominal_index(
                tokens,
                readings,
                adjective_idx,
                entry,
            ) else {
                continue;
            };
            let allowed_cases = entry.allowed_cases();
            let has_allowed_nominal = readings[noun_idx].iter().any(|analysis| {
                can_be_case_governed_for_disambiguation(analysis)
                    && analysis
                        .features
                        .case
                        .is_some_and(|case| allowed_cases.iter().any(|&expected| crate::morph::government_case_is_allowed(expected, case)))
            });
            if !has_allowed_nominal {
                continue;
            }

            let preserve_nominative = entry.complement_kind()
                == crate::morph::AdjectiveGovernmentComplementKind::DirectObject;
            remove_readings(
                readings,
                noun_idx,
                tokens,
                trace,
                DisambiguationConstraint::AdjectiveCaseGovernment,
                adjective_idx,
                |analysis| {
                    can_be_case_governed_for_disambiguation(analysis)
                        && analysis.features.case.is_some_and(|case| {
                            !(allowed_cases.iter().any(|&expected| crate::morph::government_case_is_allowed(expected, case))
                                || preserve_nominative && case == crate::morph::Case::Nominative)
                        })
                },
                |analysis| {
                    format!(
                        "case {:?} is not licensed by the matched short-adjective valency frame",
                        analysis.features.case
                    )
                },
            );
        }
    }
}

fn reliable_adjective_disambiguation_entries<'a>(
    analyses: &[crate::morph::MorphAnalysis],
    registry: &'a crate::morph::AdjectiveGovernmentRegistry,
) -> Vec<&'a crate::morph::AdjectiveGovernment> {
    if analyses.is_empty()
        || analyses.iter().any(|analysis| {
            analysis.pos != crate::morph::PartOfSpeech::Adjective
                || analysis.features.adjective_form != Some(crate::morph::AdjectiveForm::Short)
        })
    {
        return Vec::new();
    }
    let lemma = analyses[0].lemma.as_str();
    if analyses.iter().any(|analysis| analysis.lemma != lemma) {
        return Vec::new();
    }
    registry.lookup(lemma).iter().collect()
}

fn adjective_governed_nominal_index(
    tokens: &[Token<'_>],
    readings: &[Vec<crate::morph::MorphAnalysis>],
    adjective_idx: usize,
    entry: &crate::morph::AdjectiveGovernment,
) -> Option<usize> {
    let first = adjacent_word_index(tokens, adjective_idx)?;
    let nominal_start = match entry.complement_kind() {
        crate::morph::AdjectiveGovernmentComplementKind::DirectObject => {
            if token_has_competing_preposition_role(tokens, first, &readings[first]) {
                return None;
            }
            first
        },
        crate::morph::AdjectiveGovernmentComplementKind::PrepositionalObject => {
            let expected_preposition = entry.preposition()?;
            if !disambiguation_token_matches_preposition(
                tokens,
                readings,
                first,
                expected_preposition,
            ) {
                return None;
            }
            adjacent_word_index(tokens, first)?
        }
    };
    local_nominal_head_index(tokens, readings, nominal_start)
}

fn local_nominal_head_index(
    tokens: &[Token<'_>],
    readings: &[Vec<crate::morph::MorphAnalysis>],
    start_idx: usize,
) -> Option<usize> {
    let mut current = start_idx;
    for modifier_count in 0..=2 {
        if readings[current]
            .iter()
            .any(can_be_case_governed_for_disambiguation)
        {
            return Some(current);
        }
        if modifier_count == 2 || !is_reliable_modifier(&readings[current]) {
            return None;
        }
        current = adjacent_word_index(tokens, current)?;
    }
    None
}

fn disambiguation_token_matches_preposition(
    tokens: &[Token<'_>],
    readings: &[Vec<crate::morph::MorphAnalysis>],
    token_index: usize,
    expected_preposition: &str,
) -> bool {
    let Some(token) = tokens.get(token_index) else {
        return false;
    };
    token.kind == TokenKind::Word
        && morph_lookup_key(token.text) == morph_lookup_key(expected_preposition)
        && readings[token_index]
            .iter()
            .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Preposition)
}
