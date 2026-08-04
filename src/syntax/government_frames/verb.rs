fn verb_government_frames_from_tokens<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    islands: &SyntacticIslandMap,
    clause_boundaries: &ClauseBoundaryMap,
) -> Vec<GovernmentFrame<'a>> {
    let registry = crate::morph::VerbGovernmentRegistry::russian_seed();
    let mut frames = Vec::new();
    for governor_index in 0..tokens.len() {
        let Some(governor) = tokens.get(governor_index) else {
            continue;
        };
        if governor.kind != TokenKind::Word {
            continue;
        }
        let governor_analyses = ambiguity.analyses_for_token(governor_index).to_vec();
        if !can_govern_as_verb(governor.text, &governor_analyses, &registry) {
            continue;
        }
        frames.extend(direct_verb_government_frames(
            tokens,
            ambiguity,
            islands,
            clause_boundaries,
            governor_index,
            &governor_analyses,
            &registry,
        ));
        frames.extend(prepositional_verb_government_frames(
            tokens,
            ambiguity,
            islands,
            clause_boundaries,
            governor_index,
            &governor_analyses,
            &registry,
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
        let expected_cases = sorted_cases(entry.allowed_cases.iter().copied());
        for group in &groups {
            let mut frame = case_government_frame(
                tokens,
                ambiguity,
                islands,
                clause_boundaries,
                governor_index,
                governor_analyses,
                group.clone(),
                expected_cases.clone(),
                GovernmentFrameSource::VerbValencySeed,
                Some(GovernmentFrameModelRef::from_verb_government(entry)),
            );
            if frame.compatibility == crate::morph::MorphCompatibility::Incompatible
                && postverbal_group_can_be_subject(group, ambiguity, governor_analyses)
            {
                frame.blockers.push(SuppressionReason::CompetingSubjectRole);
                finalize_government_frame_safety(&mut frame);
            }
            frames.push(frame);
        }
    }
    frames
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
    let entries = prepositional_entries_for_verb_governor(governor.text, governor_analyses, registry);
    if entries.is_empty() {
        return Vec::new();
    }
    let Some(preposition_index) = following_word_after_plain_gap(tokens, governor_index) else {
        return Vec::new();
    };
    let Some(preposition) = tokens.get(preposition_index) else {
        return Vec::new();
    };
    let preposition_text = lower_ru(preposition.text);
    let Some(group_start) = following_word_after_plain_gap(tokens, preposition_index) else {
        return Vec::new();
    };

    let groups = maximal_plausible_nominal_groups(tokens, ambiguity, group_start);
    let mut frames = Vec::new();
    for entry in entries {
        if entry.preposition.as_deref() != Some(preposition_text.as_str()) {
            continue;
        }
        let expected_cases = sorted_cases(entry.allowed_cases.iter().copied());
        for group in &groups {
            frames.push(case_government_frame(
                tokens,
                ambiguity,
                islands,
                clause_boundaries,
                governor_index,
                governor_analyses,
                group.clone(),
                expected_cases.clone(),
                GovernmentFrameSource::VerbPrepositionalValencySeed,
                Some(GovernmentFrameModelRef::from_verb_government(entry)),
            ));
        }
    }
    frames
}
fn maximal_plausible_nominal_groups<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    group_start: usize,
) -> Vec<NominalGroupCandidate<'a>> {
    let analyses_for_token = |token_index| ambiguity.analyses_for_token(token_index).to_vec();
    let groups = (0..=2)
        .filter_map(|modifier_count| nominal_group_from_start(tokens, group_start, modifier_count))
        .filter(|group| nominal_group_roles_have_possible_analyses(group, &analyses_for_token))
        .collect::<Vec<_>>();
    groups
        .iter()
        .filter(|group| {
            !groups
                .iter()
                .any(|other| other.end_token > group.end_token)
        })
        .cloned()
        .collect()
}

fn postverbal_group_can_be_subject(
    group: &NominalGroupCandidate<'_>,
    ambiguity: &AmbiguityModel<'_>,
    governor_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    if !readings_prove_predicate_role(governor_analyses) {
        return false;
    }
    let subject_analyses = ambiguity
        .analyses_for_token(group.end_token)
        .iter()
        .filter(|analysis| {
            is_subject_analysis(analysis)
                && analysis.features.case == Some(crate::morph::Case::Nominative)
        })
        .collect::<Vec<_>>();
    if subject_analyses.is_empty() {
        return false;
    }
    let predicate_analyses = governor_analyses
        .iter()
        .filter(|analysis| is_predicate_analysis(analysis))
        .collect::<Vec<_>>();
    let agrees_with_predicate = subject_analyses.iter().any(|subject| {
        predicate_analyses.iter().any(|predicate| {
            crate::morph::subject_predicate_compatibility(subject, predicate)
                == crate::morph::MorphCompatibility::Compatible
        })
    });
    if !agrees_with_predicate {
        return false;
    }

    group.modifiers.iter().enumerate().all(|(offset, _)| {
        let modifier_index = group.start_token + offset * 2;
        ambiguity.analyses_for_token(modifier_index).iter().any(|modifier| {
            matches!(
                modifier.pos,
                crate::morph::PartOfSpeech::Adjective
                    | crate::morph::PartOfSpeech::Participle
                    | crate::morph::PartOfSpeech::Numeral
            ) && subject_analyses.iter().any(|subject| {
                crate::morph::adj_noun_agreement_check(modifier, subject).compatibility
                    == crate::morph::MorphCompatibility::Compatible
            })
        })
    })
}
