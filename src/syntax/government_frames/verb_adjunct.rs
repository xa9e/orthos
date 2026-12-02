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
