fn verb_government_frames_from_tokens<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    islands: &SyntacticIslandMap,
    clause_boundaries: &ClauseBoundaryMap,
) -> Vec<GovernmentFrame<'a>> {
    let registry = &*SYNTAX_VERB_GOVERNMENT;
    let mut frames = Vec::new();
    for governor_index in 0..tokens.len() {
        let Some(governor) = tokens.get(governor_index) else {
            continue;
        };
        if governor.kind != TokenKind::Word {
            continue;
        }
        let governor_analyses = ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(governor_index)).to_vec();
        if !can_govern_as_verb(governor.text, &governor_analyses, registry) {
            continue;
        }
        frames.extend(direct_verb_government_frames(
            tokens,
            ambiguity,
            islands,
            clause_boundaries,
            governor_index,
            &governor_analyses,
            registry,
        ));
        frames.extend(prepositional_verb_government_frames(
            tokens,
            ambiguity,
            islands,
            clause_boundaries,
            governor_index,
            &governor_analyses,
            registry,
        ));
    }
    frames
}

fn direct_verb_government_frames<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    islands: &SyntacticIslandMap,
    clause_boundaries: &ClauseBoundaryMap,
    governor_index: usize,
    governor_analyses: &[crate::morph::MorphAnalysis],
    registry: &crate::morph::VerbGovernmentRegistry,
) -> Vec<GovernmentFrame<'a>> {
    let Some(governor) = tokens.get(governor_index) else {
        return Vec::new();
    };
    let entries = direct_entries_for_verb_governor(governor.text, governor_analyses, registry);
    if entries.is_empty() {
        return Vec::new();
    }
    let Some(group_start) = following_word_after_plain_gap(tokens, governor_index) else {
        return Vec::new();
    };
    let groups = maximal_plausible_nominal_groups(tokens, ambiguity, group_start);
    let mut frames = Vec::new();
    for entry in entries {
        let expected_cases = direct_verb_expected_cases(
            tokens,
            governor_index,
            sorted_cases(entry.allowed_cases.iter().copied()),
        );
        for group in &groups {
            let mut frame = case_government_frame(
                tokens,
                islands,
                clause_boundaries,
                governor_index,
                governor_analyses,
                group.clone(),
                expected_cases.clone(),
                GovernmentFrameKind::Verb,
                GovernmentFrameSource::VerbValencySeed,
                Some(GovernmentFrameModelRef::from_verb_government(entry)),
            );
            if frame.compatibility == crate::morph::MorphCompatibility::Incompatible
                && direct_quantity_group_satisfies_verb_case(group, &expected_cases)
            {
                frame.compatibility = crate::morph::MorphCompatibility::Compatible;
            }
            if frame.compatibility == crate::morph::MorphCompatibility::Incompatible {
                if direct_group_can_be_recipient_before_modeled_prepositional_object(
                    tokens,
                    ambiguity,
                    governor_index,
                    governor_analyses,
                    group,
                    registry,
                ) {
                    frame
                        .blockers
                        .push(SuppressionReason::CompetingRecipientRole);
                    finalize_government_frame_safety(&mut frame);
                } else if postverbal_group_can_be_subject(group, governor_analyses)
                    && !preverbal_subject_is_already_plausible(
                        tokens,
                        ambiguity,
                        governor_index,
                        governor_analyses,
                    )
                {
                    frame.blockers.push(SuppressionReason::CompetingSubjectRole);
                    finalize_government_frame_safety(&mut frame);
                }
            }
            frames.push(frame);
        }
    }
    frames
}

fn direct_quantity_group_satisfies_verb_case(
    group: &ResolvedNominalGroupCandidate<'_>,
    expected_cases: &[crate::morph::Case],
) -> bool {
    if expected_cases.len() != 1 {
        return false;
    }
    let verb_case = expected_cases[0];
    let Some(governing_numeral) = group.modifiers().iter().rev().find(|modifier| {
        !modifier.analyses().is_empty()
            && modifier
                .analyses()
                .iter()
                .all(|analysis| analysis.pos == crate::morph::PartOfSpeech::Numeral)
    }) else {
        return false;
    };

    let expectations = governing_numeral
        .analyses()
        .iter()
        .filter(|analysis| analysis.features.case == Some(verb_case))
        .filter_map(crate::morph::numeral_government_expectation)
        .collect::<BTreeSet<_>>();
    if expectations.len() != 1 {
        return false;
    }
    let Some(expectation) = expectations.iter().next().copied() else {
        return false;
    };
    group.head().analyses().iter().any(|analysis| {
        analysis.features.case == Some(expectation.case)
            && analysis.features.number == Some(expectation.number)
    })
}

fn prepositional_verb_government_frames<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    islands: &SyntacticIslandMap,
    clause_boundaries: &ClauseBoundaryMap,
    governor_index: usize,
    governor_analyses: &[crate::morph::MorphAnalysis],
    registry: &crate::morph::VerbGovernmentRegistry,
) -> Vec<GovernmentFrame<'a>> {
    let Some(governor) = tokens.get(governor_index) else {
        return Vec::new();
    };
    let entries =
        prepositional_entries_for_verb_governor(governor.text, governor_analyses, registry);
    if entries.is_empty() {
        return Vec::new();
    }
    let Some(first_after_governor) = following_word_after_plain_gap(tokens, governor_index) else {
        return Vec::new();
    };

    let mut preposition_indexes = vec![first_after_governor];
    if !direct_entries_for_verb_governor(governor.text, governor_analyses, registry).is_empty() {
        for recipient_group in
            maximal_plausible_nominal_groups(tokens, ambiguity, first_after_governor)
        {
            if clear_recipient_candidate(&recipient_group)
                && let Some(preposition_index) =
                    following_word_after_plain_gap(tokens, recipient_group.structural().end_token())
            {
                preposition_indexes.push(preposition_index);
            }
        }
    }
    preposition_indexes.sort_unstable();
    preposition_indexes.dedup();

    let mut frames = Vec::new();
    for preposition_index in preposition_indexes {
        let Some(preposition) = tokens.get(preposition_index) else {
            continue;
        };
        let preposition_text = lower_ru(preposition.text);
        let Some(group_start) = following_word_after_plain_gap(tokens, preposition_index) else {
            continue;
        };
        let groups = maximal_plausible_nominal_groups(tokens, ambiguity, group_start);
        for entry in &entries {
            if entry.preposition.as_deref() != Some(preposition_text.as_str()) {
                continue;
            }
            let expected_cases = sorted_cases(entry.allowed_cases.iter().copied());
            for group in &groups {
                frames.push(case_government_frame(
                    tokens,
                    islands,
                    clause_boundaries,
                    governor_index,
                    governor_analyses,
                    group.clone(),
                    expected_cases.clone(),
                    GovernmentFrameKind::Verb,
                    GovernmentFrameSource::VerbPrepositionalValencySeed,
                    Some(GovernmentFrameModelRef::from_verb_government(entry)),
                ));
            }
        }
    }
    frames
}
fn maximal_plausible_nominal_groups<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    group_start: usize,
) -> Vec<ResolvedNominalGroupCandidate<'a>> {
    let analyses_for_token = |token_index| {
        ambiguity
            .analyses_for_token(crate::analysis::TokenIndex::new(token_index))
            .to_vec()
    };
    let groups = (0..=2)
        .filter_map(|modifier_count| nominal_group_from_start(tokens, group_start, modifier_count))
        .filter_map(|group| resolve_nominal_group_roles(group, &analyses_for_token))
        .collect::<Vec<_>>();
    groups
        .iter()
        .filter(|group| {
            !groups.iter().any(|other| {
                other.structural().end_token() > group.structural().end_token()
            })
        })
        .cloned()
        .collect()
}

fn direct_group_can_be_recipient_before_modeled_prepositional_object(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    governor_index: usize,
    governor_analyses: &[crate::morph::MorphAnalysis],
    group: &ResolvedNominalGroupCandidate<'_>,
    registry: &crate::morph::VerbGovernmentRegistry,
) -> bool {
    if !clear_recipient_candidate(group) {
        return false;
    }

    let Some(preposition_index) =
        following_word_after_plain_gap(tokens, group.structural().end_token())
    else {
        return false;
    };
    let preposition = lower_ru(tokens[preposition_index].text);
    let matching_entries = prepositional_entries_for_verb_governor(
        tokens[governor_index].text,
        governor_analyses,
        registry,
    )
    .into_iter()
    .filter(|entry| entry.preposition.as_deref() == Some(preposition.as_str()))
    .collect::<Vec<_>>();
    if matching_entries.is_empty() {
        return false;
    }

    let Some(complement_start) = following_word_after_plain_gap(tokens, preposition_index) else {
        return false;
    };
    !maximal_plausible_nominal_groups(tokens, ambiguity, complement_start).is_empty()
}

fn clear_recipient_candidate(group: &ResolvedNominalGroupCandidate<'_>) -> bool {
    let recipient_analyses = group.head().analyses();
    let recipient_has_dative = recipient_analyses
        .iter()
        .any(|analysis| analysis.features.case == Some(crate::morph::Case::Dative));
    let recipient_is_animate_or_named = recipient_analyses.iter().any(|analysis| {
        analysis.features.animacy == Some(crate::morph::Animacy::Animate)
            || analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::ProperName)
    });
    let recipient_readings_are_oblique_nominals = !recipient_analyses.is_empty()
        && recipient_analyses.iter().all(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Noun | crate::morph::PartOfSpeech::Pronoun
            ) && matches!(
                analysis.features.case,
                Some(crate::morph::Case::Dative | crate::morph::Case::Prepositional)
            )
        });
    recipient_has_dative && recipient_is_animate_or_named && recipient_readings_are_oblique_nominals
}
