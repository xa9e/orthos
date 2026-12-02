/// Uses modeled direct-object valency to remove impossible oblique case
/// readings from a local nominal head. The head may follow the verb directly or
/// through at most two reliable full-form modifiers. Nominative readings are
/// preserved when the predicate can still license a third-person/postverbal
/// subject; a predicate proven to be first/second person may eliminate that
/// alternative. A genuine case error is left untouched when no allowed reading
/// exists at all.
fn apply_verb_case_government(
    tokens: &[Token<'_>],
    readings: &mut [Vec<crate::morph::MorphAnalysis>],
    verbs: &crate::morph::VerbGovernmentRegistry,
    trace: &mut DisambiguationTrace,
) {
    for verb_idx in 0..tokens.len() {
        let verb_readings = &readings[verb_idx];
        if verb_readings.is_empty()
            || !verb_readings.iter().all(|analysis| {
                matches!(
                    analysis.pos,
                    crate::morph::PartOfSpeech::Verb | crate::morph::PartOfSpeech::Gerund
                ) && !verbs.direct_entries_for_lemma(&analysis.lemma).is_empty()
            })
        {
            continue;
        }
        let Some(next_idx) = local_governed_nominal_index(tokens, readings, verb_idx) else {
            continue;
        };
        let allowed_cases = direct_verb_expected_cases(
            tokens, verb_idx,
            verb_readings.iter().flat_map(|analysis| verbs.direct_cases_for_lemma(&analysis.lemma))
                .collect::<BTreeSet<_>>().into_iter().collect(),
        ).into_iter().collect::<BTreeSet<_>>();
        if allowed_cases.is_empty() {
            continue;
        }
        let has_allowed_nominal = readings[next_idx].iter().any(|analysis| {
            can_be_case_governed_for_disambiguation(analysis)
                && analysis
                    .features
                    .case
                    .is_some_and(|case| allowed_cases.iter().any(|&expected| crate::morph::government_case_is_allowed(expected, case)))
        });
        if !has_allowed_nominal {
            continue;
        }
        let preserve_nominative = verb_readings.iter().any(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Gerund
                || !matches!(
                    analysis.features.person,
                    Some(crate::morph::Person::First | crate::morph::Person::Second)
                )
        });

        remove_readings(
            readings,
            next_idx,
            tokens,
            trace,
            DisambiguationConstraint::VerbCaseGovernment,
            verb_idx,
            |analysis| {
                can_be_case_governed_for_disambiguation(analysis)
                    && analysis.features.case.is_some_and(|case| {
                        !(allowed_cases.iter().any(|&expected| crate::morph::government_case_is_allowed(expected, case))
                            || preserve_nominative && case == crate::morph::Case::Nominative)
                    })
            },
            |analysis| {
                format!(
                    "case {:?} is not licensed by the local verb's modeled direct-object valency",
                    analysis.features.case
                )
            },
        );
    }
}

fn can_be_case_governed_for_disambiguation(analysis: &crate::morph::MorphAnalysis) -> bool {
    matches!(
        analysis.pos,
        crate::morph::PartOfSpeech::Noun
            | crate::morph::PartOfSpeech::Pronoun
            | crate::morph::PartOfSpeech::Numeral
    )
}

/// Finds the local nominal head governed by `verb_idx` without crossing a
/// relation boundary. A direct nominal is accepted immediately; otherwise we
/// cross at most two words whose entire reading set proves a full attributive
/// modifier role. Punctuation, prepositions, adverbs, unknown morphology, and
/// mixed modifier/non-modifier readings terminate the search.
fn local_governed_nominal_index(
    tokens: &[Token<'_>],
    readings: &[Vec<crate::morph::MorphAnalysis>],
    verb_idx: usize,
) -> Option<usize> {
    let mut current = verb_complement_start(tokens, verb_idx, |index| &readings[index])?;
    // Preserve the disambiguator's paragraph boundary invariant even when
    // the frame builder retains a blocked structural relation.
    if tokens[verb_idx + 1..current].iter().any(|token| {
        token.kind == TokenKind::Whitespace && !disambiguation_whitespace_is_local(token)
    }) {
        return None;
    }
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
