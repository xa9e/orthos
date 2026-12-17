/// Keeps only readings that participate in at least one agreeing
/// modifier-head combination, when the partner token is reliable.
fn apply_modifier_head_agreement(
    tokens: &[Token<'_>],
    readings: &mut [Vec<crate::morph::MorphAnalysis>],
    prepositions: &crate::morph::PrepositionGovernmentRegistry,
    trace: &mut DisambiguationTrace,
) {
    for left_idx in 0..tokens.len() {
        let Some(right_idx) = adjacent_word_index(tokens, left_idx) else {
            continue;
        };
        if tokens[left_idx].kind != TokenKind::Word {
            continue;
        }
        if modifier_is_fixed_prepositional_complement(tokens, left_idx, prepositions) {
            continue;
        }
        if modifier_is_relative_pronoun_after_clause_boundary(tokens, readings, left_idx) {
            continue;
        }
        if modifier_has_competing_prepositional_substantive_reading(
            tokens,
            readings,
            left_idx,
            right_idx,
            prepositions,
        ) {
            continue;
        }
        let modifier_reliable = is_reliable_modifier(&readings[left_idx]);
        let head_reliable = is_reliable_noun(&readings[right_idx]);
        if !modifier_reliable && !head_reliable {
            continue;
        }
        let has_agreeing_pair = readings[left_idx].iter().any(|adj| {
            is_full_modifier(adj)
                && readings[right_idx].iter().any(|noun| {
                    noun.pos == crate::morph::PartOfSpeech::Noun
                        && crate::morph::can_agree_as_adj_noun(adj, noun)
                })
        });
        // A real agreement error must stay visible to detectors.
        if !has_agreeing_pair {
            continue;
        }

        if modifier_reliable {
            let modifier_readings = readings[left_idx].clone();
            remove_readings(
                readings,
                right_idx,
                tokens,
                trace,
                DisambiguationConstraint::ModifierHeadAgreement,
                left_idx,
                |analysis| {
                    analysis.pos == crate::morph::PartOfSpeech::Noun
                        && analysis.agreement_signature().is_complete_for_adj_noun()
                        && !modifier_readings
                            .iter()
                            .any(|adj| crate::morph::can_agree_as_adj_noun(adj, analysis))
                },
                |_| "noun reading agrees with no reading of the adjacent modifier".to_owned(),
            );
        }
        if head_reliable {
            let head_readings = readings[right_idx].clone();
            remove_readings(
                readings,
                left_idx,
                tokens,
                trace,
                DisambiguationConstraint::ModifierHeadAgreement,
                right_idx,
                |analysis| {
                    is_full_modifier(analysis)
                        && analysis.agreement_signature().is_complete_for_adj_noun()
                        && !head_readings
                            .iter()
                            .any(|noun| crate::morph::can_agree_as_adj_noun(analysis, noun))
                },
                |_| "modifier reading agrees with no reading of the adjacent noun".to_owned(),
            );
        }
    }
}

fn modifier_has_competing_prepositional_substantive_reading(
    tokens: &[Token<'_>],
    readings: &[Vec<crate::morph::MorphAnalysis>],
    modifier_index: usize,
    head_index: usize,
    prepositions: &crate::morph::PrepositionGovernmentRegistry,
) -> bool {
    let Some(preposition_index) = previous_adjacent_word_index(tokens, modifier_index) else {
        return false;
    };
    let preposition = lower_ru(tokens[preposition_index].text);
    let allowed_cases = prepositions
        .lookup(&preposition)
        .iter()
        .flat_map(|entry| entry.allowed_cases.iter().copied())
        .collect::<BTreeSet<_>>();
    if allowed_cases.is_empty() {
        return false;
    }

    readings[modifier_index].iter().any(|analysis| {
        is_full_modifier(analysis)
            && !analysis.features.normalized_tags.contains("anum")
            && (analysis.features.normalized_tags.contains("apro")
                || analysis.features.normalized_tags.contains("subx"))
            && analysis
                .features
                .case
                .is_some_and(|case| allowed_cases.iter().any(|&expected| crate::morph::government_case_is_allowed(expected, case)))
            && !readings[head_index].iter().any(|head| {
                head.pos == crate::morph::PartOfSpeech::Noun
                    && crate::morph::can_agree_as_adj_noun(analysis, head)
            })
    })
}

fn modifier_is_relative_pronoun_after_clause_boundary(
    tokens: &[Token<'_>],
    readings: &[Vec<crate::morph::MorphAnalysis>],
    modifier_index: usize,
) -> bool {
    if !readings[modifier_index]
        .iter()
        .any(is_relative_pronoun_reading)
    {
        return false;
    }
    let Some(previous) = previous_non_whitespace_index(tokens, modifier_index) else {
        return false;
    };
    // In "код которой модели используют" the singular genitive of
    // модели cannot erase its plural nominative reading as the subject.
    (tokens[previous].kind == TokenKind::Punctuation && tokens[previous].text == ",")
        || fronted_relative_witness(tokens, modifier_index, |i| readings[i].as_slice()).is_some()
}
