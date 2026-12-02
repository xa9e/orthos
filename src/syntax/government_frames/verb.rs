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
    let Some(group_start) = verb_complement_start(tokens, governor_index, |index| {
        ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index))
    }) else {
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
                if direct_group_can_be_recipient_before_direct_object(
                    tokens, ambiguity, group, entry,
                ) || direct_group_can_be_recipient_before_modeled_prepositional_object(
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
    let Some(first_after_governor) = verb_complement_start(tokens, governor_index, |index| {
        ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index))
    }) else {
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
    preposition_indexes.extend(verb_prepositions_after_temporal_adjuncts(
        tokens, ambiguity, islands, clause_boundaries, governor_index,
        first_after_governor,
    ));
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
                let mut frame = case_government_frame(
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
                );
                constrain_prepositional_quantity(&mut frame, group);
                if frame.compatibility == crate::morph::MorphCompatibility::Incompatible
                    && prepositional_group_can_be_temporal_adjunct(tokens, preposition_index, group)
                {
                    frame.blockers.push(SuppressionReason::CompetingAdjunctRole);
                    finalize_government_frame_safety(&mut frame);
                }
                frames.push(frame);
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
    // A short adjective homonym cannot introduce an attributive group.
    // Preserve the noun head in e.g. "права доступа" instead of
    // replacing it with its genitive dependent through maximality.
    let plausible = groups.iter().filter(|group| {
        !group_is_short_adjective_genitive_misattachment(group, &groups)
    }).collect::<Vec<_>>();
    plausible
        .iter()
        .copied()
        .filter(|group| {
            !plausible.iter().any(|other| {
                other.structural().end_token() > group.structural().end_token()
            })
        })
        .cloned()
        .collect()
}

fn group_is_short_adjective_genitive_misattachment(
    group: &ResolvedNominalGroupCandidate<'_>,
    alternatives: &[ResolvedNominalGroupCandidate<'_>],
) -> bool {
    use crate::morph::{AdjectiveForm, Case, PartOfSpeech};
    let [modifier] = group.modifiers() else {
        return false;
    };
    if !group.structural().blockers.is_empty()
        || modifier.analyses().is_empty()
        || !modifier.analyses().iter().all(|a| {
            a.pos == PartOfSpeech::Adjective
                && a.features.adjective_form == Some(AdjectiveForm::Short)
        })
        || !group.head().analyses().iter().all(|a| {
            a.pos == PartOfSpeech::Noun && a.features.case == Some(Case::Genitive)
        })
    {
        return false;
    }
    alternatives.iter().any(|alternative| {
        alternative.modifiers().is_empty()
            && alternative.head().structural().token_index == modifier.structural().token_index
            && alternative.head().analyses().iter().any(|a| a.pos == PartOfSpeech::Noun)
    })
}

// Only a closed set of lexical adverbs can be transparent. A short-neuter
// adjective homonym is allowed after a proven verbal predicate, but not a
// nominal, full adjective, or competing verb reading. Never step through
// a clause marker, ambiguous noun, another predicate, punctuation, or a newline. Share this decision with disambiguation.
fn verb_complement_start<'a>(
    tokens: &[Token<'_>],
    governor_index: usize,
    analyses: impl Fn(usize) -> &'a [crate::morph::MorphAnalysis],
) -> Option<usize> {
    let mut current = following_word_after_plain_gap(tokens, governor_index)?;
    let mut skipped = 0;
    while matches!(lower_ru(tokens[current].text).as_str(),
        "внимательно" | "регулярно" | "аккуратно" | "постоянно" | "совершенно"
        | "постепенно" | "строго" | "полностью" | "тщательно" | "сейчас"
        | "часто" | "быстро" | "медленно" | "спокойно" | "успешно")
    {
        let readings = analyses(current);
        let has_adverb = readings.iter().any(|a| a.pos == crate::morph::PartOfSpeech::Adverb);
        let finite_or_infinitive = !analyses(governor_index).is_empty()
            && analyses(governor_index).iter().all(|a| {
                a.pos == crate::morph::PartOfSpeech::Verb
                    && (matches!(a.features.verb_form, Some(crate::morph::VerbForm::Finite | crate::morph::VerbForm::Infinitive))
                        || a.features.verb_form.is_none()
                            && a.features.number.is_some()
                            && a.features.tense.is_some())
            });
        if !has_adverb || !readings.iter().all(|a| {
            a.pos == crate::morph::PartOfSpeech::Adverb
                || finite_or_infinitive && a.pos == crate::morph::PartOfSpeech::Adjective
                    && a.features.adjective_form == Some(crate::morph::AdjectiveForm::Short)
                    && a.features.gender == Some(crate::morph::Gender::Neuter)
        }) {
            break;
        }
        if skipped == 2 || tokens[current - 1].text.contains(['\n', '\r']) {
            return None;
        }
        let next = following_word_after_plain_gap(tokens, current)?;
        if tokens[next - 1].text.contains(['\n', '\r']) {
            return None;
        }
        current = next;
        skipped += 1;
    }
    Some(current)
}
