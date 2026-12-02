/// Resolves noun case/number homonymy licensed by a reliable cardinal numeral.
///
/// In nominative/accusative quantity phrases Russian paucal numerals govern
/// genitive singular (`два дома`), while five-and-up govern genitive plural
/// (`пять домов`). Unambiguous dative, instrumental and prepositional cardinal
/// forms require a plural noun in the same case (`двум домам`, `пятью домами`).
/// Collective numerals are excluded because their noun compatibility has
/// additional semantic/animacy constraints handled by the specialized model. We only prune when at least one noun reading
/// is positively compatible; if all readings are incompatible, the phrase is a
/// likely real error and must remain untouched for the quantity detector.
fn apply_numeral_case_number_government(
    tokens: &[Token<'_>],
    readings: &mut [Vec<crate::morph::MorphAnalysis>],
    trace: &mut DisambiguationTrace,
) {
    for numeral_idx in 0..tokens.len() {
        if !is_reliable_quantity_numeral(&readings[numeral_idx]) {
            continue;
        }
        let Some(noun_idx) = quantity_head_after_numeral(tokens, readings, numeral_idx) else {
            continue;
        };
        if readings[noun_idx].iter().all(|noun| {
            noun.pos == crate::morph::PartOfSpeech::Noun
                && noun
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::Indeclinable)
        }) {
            // An indeclinable surface does not encode the governed case/number.
            // Keep its readings explicit so semantic quantity number remains
            // available to subject-predicate reasoning.
            continue;
        }
        let numeral_readings = readings[numeral_idx].clone();
        let has_compatible_noun = readings[noun_idx].iter().any(|noun| {
            noun.pos == crate::morph::PartOfSpeech::Noun
                && numeral_readings.iter().any(|numeral| {
                    crate::morph::numeral_government_compatibility(numeral, noun)
                        == crate::morph::MorphCompatibility::Compatible
                })
        });
        if !has_compatible_noun {
            continue;
        }

        remove_readings(
            readings,
            noun_idx,
            tokens,
            trace,
            DisambiguationConstraint::NumeralCaseNumberGovernment,
            numeral_idx,
            |noun| {
                noun.pos == crate::morph::PartOfSpeech::Noun
                    && numeral_readings.iter().all(|numeral| {
                        crate::morph::numeral_government_compatibility(numeral, noun)
                            == crate::morph::MorphCompatibility::Incompatible
                    })
            },
            |noun| {
                format!(
                    "case/number {:?}/{:?} is incompatible with the adjacent numeral's modeled quantity government",
                    noun.features.case, noun.features.number
                )
            },
        );
    }
}

fn is_reliable_quantity_numeral(readings: &[crate::morph::MorphAnalysis]) -> bool {
    if readings.is_empty() {
        return false;
    }
    let mut class = None;
    let mut expectation = None;
    for analysis in readings {
        if analysis.pos != crate::morph::PartOfSpeech::Numeral {
            return false;
        }
        let current_class = crate::morph::numeral_government_class(analysis);
        if !matches!(
            current_class,
            crate::morph::NumeralGovernmentClass::Paucal
                | crate::morph::NumeralGovernmentClass::Many
        ) {
            return false;
        }
        let Some(current_expectation) = crate::morph::numeral_government_expectation(analysis) else {
            return false;
        };
        if class.is_some_and(|known| known != current_class)
            || expectation.is_some_and(|known| known != current_expectation)
        {
            return false;
        }
        class = Some(current_class);
        expectation = Some(current_expectation);
    }
    class.is_some() && expectation.is_some()
}

/// Finds the quantified noun across at most two reliable full-form modifiers.
/// Punctuation, unknown words, conjunctions, and other POS readings stop the
/// relation rather than widening the disambiguation window speculatively.
fn quantity_head_after_numeral(
    tokens: &[Token<'_>],
    readings: &[Vec<crate::morph::MorphAnalysis>],
    numeral_idx: usize,
) -> Option<usize> {
    let mut current = numeral_idx;
    for _ in 0..=2 {
        let next = adjacent_word_index(tokens, current)?;
        // A composable second cardinal is not a modifier of the first.
        // In particular, external ADJF `один` cannot let `двадцать`
        // govern the noun of `двадцать один`.
        if current == numeral_idx
            && reliable_numeral_component_class(&readings[current])
                .zip(reliable_numeral_component_class(&readings[next]))
                .is_some_and(|(left, right)| numeral_component_classes_can_compose(left, right))
        {
            return None;
        }
        if readings[next].iter().any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
        {
            return Some(next);
        }
        if !is_reliable_modifier(&readings[next]) {
            return None;
        }
        current = next;
    }
    None
}
