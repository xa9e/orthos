fn adjective_government_frames_from_tokens<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    islands: &SyntacticIslandMap,
    clause_boundaries: &ClauseBoundaryMap,
) -> Vec<GovernmentFrame<'a>> {
    let registry = &*SYNTAX_ADJECTIVE_GOVERNMENT;
    let mut frames = Vec::new();

    for governor_index in 0..tokens.len() {
        let Some(governor) = tokens.get(governor_index) else {
            continue;
        };
        if governor.kind != TokenKind::Word {
            continue;
        }
        let governor_analyses = ambiguity
            .analyses_for_token(crate::analysis::TokenIndex::new(governor_index))
            .to_vec();
        let entries = reliable_short_adjective_government_entries(&governor_analyses, registry);
        if entries.is_empty() {
            continue;
        }
        let Some(first_after_governor) = following_word_after_plain_gap(tokens, governor_index) else {
            continue;
        };
        for entry in entries {
            let group_start = match entry.complement_kind() {
                crate::morph::AdjectiveGovernmentComplementKind::DirectObject => {
                    if token_has_competing_preposition_role(tokens, first_after_governor, ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(first_after_governor))) {
                        continue;
                    }
                    first_after_governor
                }
                crate::morph::AdjectiveGovernmentComplementKind::PrepositionalObject => {
                    let Some(expected_preposition) = entry.preposition() else {
                        continue;
                    };
                    if !token_can_be_expected_preposition(
                        tokens,
                        ambiguity,
                        first_after_governor,
                        expected_preposition,
                    ) {
                        continue;
                    }
                    let Some(group_start) =
                        following_word_after_plain_gap(tokens, first_after_governor)
                    else {
                        continue;
                    };
                    group_start
                }
            };
            let expected_cases = sorted_cases(entry.allowed_cases().iter().copied());
            for group in maximal_plausible_nominal_groups(tokens, ambiguity, group_start) {
                let mut frame = case_government_frame(
                    tokens,
                    islands,
                    clause_boundaries,
                    governor_index,
                    &governor_analyses,
                    group.clone(),
                    expected_cases.clone(),
                    GovernmentFrameKind::Adjective,
                    GovernmentFrameSource::AdjectiveValencySeed,
                    Some(GovernmentFrameModelRef::from_adjective_government(entry)),
                );
                if entry.complement_kind()
                    == crate::morph::AdjectiveGovernmentComplementKind::DirectObject
                    && frame.compatibility == crate::morph::MorphCompatibility::Incompatible
                    && postverbal_group_can_be_subject(&group, &governor_analyses)
                {
                    frame.blockers.push(SuppressionReason::CompetingSubjectRole);
                    finalize_government_frame_safety(&mut frame);
                }
                frames.push(frame);
            }
        }
    }
    frames
}

fn reliable_short_adjective_government_entries<'a>(
    analyses: &[crate::morph::MorphAnalysis],
    registry: &'a crate::morph::AdjectiveGovernmentRegistry,
) -> Vec<&'a crate::morph::AdjectiveGovernment> {
    use crate::morph::{AdjectiveForm, PartOfSpeech, Voice};
    let is_short_adjective = |analysis: &crate::morph::MorphAnalysis| {
        analysis.pos == PartOfSpeech::Adjective
            && analysis.features.adjective_form == Some(AdjectiveForm::Short)
    };
    let Some(adjective) = analyses.iter().find(|analysis| is_short_adjective(analysis)) else {
        return Vec::new();
    };
    let lemma = adjective.lemma.as_str();
    if analyses.iter().all(|analysis| is_short_adjective(analysis) && analysis.lemma == lemma) {
        return registry.lookup(lemma).iter().collect();
    }

    // Reviewed shared valency, not a general preference for adjectives over
    // participles: "уверенный в чём" and passive "уверить кого в чём"
    // agree on the same prepositional complement. Retain every reading.
    // Other ambiguous lemmas require separately established evidence.
    if lemma != "уверенный" || !analyses.iter().all(|analysis| {
        (is_short_adjective(analysis) && analysis.lemma == lemma)
            || (analysis.pos == PartOfSpeech::Participle
                && analysis.lemma == "уверить"
                && analysis.features.adjective_form == Some(AdjectiveForm::Short)
                && analysis.features.voice == Some(Voice::Passive))
    }) {
        return Vec::new();
    }
    registry.lookup(lemma).iter().filter(|entry| {
        entry.preposition() == Some("в")
            && entry.allowed_cases().len() == 1
            && entry.allowed_cases().contains(&crate::morph::Case::Prepositional)
    }).collect()
}

fn token_can_be_expected_preposition(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    token_index: usize,
    expected_preposition: &str,
) -> bool {
    let Some(token) = tokens.get(token_index) else {
        return false;
    };
    token.kind == TokenKind::Word
        && morph_lookup_key(token.text) == morph_lookup_key(expected_preposition)
        && ambiguity
            .analyses_for_token(crate::analysis::TokenIndex::new(token_index))
            .iter()
            .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Preposition)
}

fn token_has_competing_preposition_role(
    tokens: &[Token<'_>],
    index: usize,
    readings: &[crate::morph::MorphAnalysis],
) -> bool {
    crate::morph::is_known_russian_preposition(tokens[index].text)
        && readings.iter().any(|a| a.pos == crate::morph::PartOfSpeech::Preposition)
}
