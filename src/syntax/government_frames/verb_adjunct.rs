/// A time-of-day or season in the instrumental can modify a whole
/// clause («помогу утром», «доступны этой зимой», «закончу проверку
/// вечером»). Require an actual instrumental reading and matching
/// modifiers; this never licenses a case repair or a subject edge.
fn instrumental_group_can_be_time_adjunct(group: &ResolvedNominalGroupCandidate<'_>) -> bool {
    use crate::morph::{Case, Number, PartOfSpeech};

    group.structural().is_actionable() && group.head().analyses().iter().any(|head| {
        head.pos == PartOfSpeech::Noun
            && head.features.case == Some(Case::Instrumental)
            && head.features.number == Some(Number::Singular)
            && matches!(head.lemma.as_str(),
                "утро" | "день" | "вечер" | "ночь" | "весна" | "лето" | "осень" | "зима")
            && group.modifiers().iter().all(|modifier| {
                modifier.analyses().iter().any(|a| {
                    a.pos.can_modify_noun() && a.features.case == Some(Case::Instrumental)
                        && crate::morph::can_agree_as_adj_noun(a, head)
                })
            })
    })
}

/// A source-time phrase ("с утра", "с прошлого понедельника") competes
/// with a modeled instrumental complement after "с". Only reviewed time
/// nouns with an actual genitive reading license this alternative.
/// Do not infer an adjunct from arbitrary genitive objects or from an
/// ill-formed temporal phrase; ordinary preposition government still applies.
fn prepositional_group_can_be_temporal_adjunct(
    tokens: &[Token<'_>],
    preposition_index: usize,
    group: &ResolvedNominalGroupCandidate<'_>,
) -> bool {
    use crate::morph::{Case, Number, PartOfSpeech};
    if !matches!(lower_ru(tokens[preposition_index].text).as_str(), "с" | "со")
        || !group.structural().is_actionable()
        || !gap_blockers_after(tokens, preposition_index).is_empty()
    {
        return false;
    }
    group.head().analyses().iter().any(|head| {
        head.pos == PartOfSpeech::Noun
            && head.features.case == Some(Case::Genitive)
            && head.features.number == Some(Number::Singular)
            && matches!(lower_ru(&head.lemma).as_str(),
                "утро" | "вечер" | "ночь" | "полдень" | "полночь"
                | "понедельник" | "вторник" | "четверг"
                | "пятница" | "суббота" | "воскресенье"
                | "январь" | "февраль" | "март" | "апрель" | "май"
                | "июнь" | "июль" | "август" | "сентябрь" | "октябрь"
                | "ноябрь" | "декабрь" | "весна"
                | "лето" | "осень" | "зима")
            && group.modifiers().iter().all(|modifier| {
                modifier.analyses().iter().any(|analysis| {
                    analysis.features.case == Some(Case::Genitive)
                        && crate::morph::can_agree_as_adj_noun(analysis, head)
                })
            })
    })
}

/// Walk only whole, locally proven source-time phrases. Ambiguous group
/// lengths, incomplete evidence and any structural boundary stop the walk.
fn verb_prepositions_after_temporal_adjuncts(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    islands: &SyntacticIslandMap,
    clause_boundaries: &ClauseBoundaryMap,
    governor: usize,
    first: usize,
) -> Vec<usize> {
    if tokens[governor + 1..first].iter().any(|token| {
        token.kind == TokenKind::Whitespace && token.text.contains(['\r', '\n'])
    }) {
        return Vec::new();
    }
    let mut result = Vec::new();
    let mut current = first;
    for _ in 0..2 {
        if !matches!(lower_ru(tokens[current].text).as_str(), "с" | "со")
            || !government_boundary_blockers_for_link(governor, current, islands, clause_boundaries).is_empty()
        {
            break;
        }
        let Some(start) = following_word_after_plain_gap(tokens, current) else { break; };
        let groups = maximal_plausible_nominal_groups(tokens, ambiguity, start);
        let [group] = groups.as_slice() else { break; };
        if !prepositional_group_can_be_temporal_adjunct(tokens, current, group) {
            break;
        }
        let end = group.structural().end_token();
        if !gap_blockers_after(tokens, end).is_empty() {
            break;
        }
        let Some(next) = following_word_after_plain_gap(tokens, end) else { break; };
        if !crate::morph::is_known_russian_preposition(tokens[next].text)
            || !government_boundary_blockers_for_link(governor, next, islands, clause_boundaries).is_empty()
        {
            break;
        }
        result.push(next);
        current = next;
    }
    result
}
