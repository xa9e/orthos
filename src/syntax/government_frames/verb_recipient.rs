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

/// A dative recipient can precede the accusative content of "читать":
/// "читала другу книгу". Require an actual following accusative group,
/// rather than assuming that an arbitrary dative is licensed.
fn direct_group_can_be_recipient_before_direct_object(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    group: &ResolvedNominalGroupCandidate<'_>,
    entry: &crate::morph::VerbGovernment,
) -> bool {
    if entry.lemma != "читать" || !clear_recipient_candidate(group) {
        return false;
    }
    let Some(start) = following_word_after_plain_gap(tokens, group.structural().end_token()) else {
        return false;
    };
    if tokens[start - 1].text.contains(['\n', '\r']) {
        return false;
    }
    maximal_plausible_nominal_groups(tokens, ambiguity, start).iter().any(|object| {
        object.structural().is_actionable()
            && object.head().analyses().iter().any(|a| a.features.case == Some(crate::morph::Case::Accusative))
    })
}
