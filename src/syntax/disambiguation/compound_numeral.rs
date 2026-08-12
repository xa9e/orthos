/// Propagates a proven grammatical case across adjacent components of one
/// compound cardinal numeral.
///
/// The constraint activates only when both positions are pure NUMR readings
/// with stable canonical component classes and the class pair can compose
/// structurally (for example `двадцать` + `два`). It never removes a reading
/// unless the neighbouring component already has exactly one case and the
/// target component contains that same case reading.
fn apply_compound_numeral_case_agreement(
    tokens: &[Token<'_>],
    readings: &mut [Vec<crate::morph::MorphAnalysis>],
    trace: &mut DisambiguationTrace,
) {
    for left_idx in 0..tokens.len() {
        let Some(right_idx) = adjacent_word_index(tokens, left_idx) else {
            continue;
        };
        let Some(left_class) = reliable_numeral_component_class(&readings[left_idx]) else {
            continue;
        };
        let Some(right_class) = reliable_numeral_component_class(&readings[right_idx]) else {
            continue;
        };
        if !numeral_component_classes_can_compose(left_class, right_class) {
            continue;
        }

        if let Some(case) = unique_numeral_case(&readings[left_idx]) {
            prune_compound_component_to_case(tokens, readings, trace, right_idx, left_idx, case);
        }
        if let Some(case) = unique_numeral_case(&readings[right_idx]) {
            prune_compound_component_to_case(tokens, readings, trace, left_idx, right_idx, case);
        }
    }
}

fn reliable_numeral_component_class(
    readings: &[crate::morph::MorphAnalysis],
) -> Option<NumeralComponentClass> {
    if readings.is_empty()
        || readings
            .iter()
            .any(|analysis| analysis.pos != crate::morph::PartOfSpeech::Numeral)
    {
        return None;
    }
    let mut classes = readings
        .iter()
        .map(|analysis| numeral_component_class_for_surface(&analysis.lemma))
        .collect::<BTreeSet<_>>();
    if classes.len() != 1 {
        return None;
    }
    let class = classes.pop_first()?;
    (class != NumeralComponentClass::Unknown).then_some(class)
}

fn unique_numeral_case(readings: &[crate::morph::MorphAnalysis]) -> Option<crate::morph::Case> {
    let cases = readings
        .iter()
        .filter_map(|analysis| analysis.features.case)
        .collect::<BTreeSet<_>>();
    if cases.len() != 1 {
        return None;
    }
    cases.iter().next().copied()
}

fn prune_compound_component_to_case(
    tokens: &[Token<'_>],
    readings: &mut [Vec<crate::morph::MorphAnalysis>],
    trace: &mut DisambiguationTrace,
    token_index: usize,
    evidence_index: usize,
    case: crate::morph::Case,
) {
    if !readings[token_index]
        .iter()
        .any(|analysis| analysis.features.case == Some(case))
    {
        return;
    }
    remove_readings(
        readings,
        token_index,
        tokens,
        trace,
        DisambiguationConstraint::CompoundNumeralCaseAgreement,
        evidence_index,
        |analysis| analysis.features.case.is_some_and(|observed| observed != case),
        |analysis| {
            format!(
                "case {:?} conflicts with compound-numeral component case {case:?}",
                analysis.features.case
            )
        },
    );
}
