fn subject_is_head_of_prepositional_nominal_group(
    tokens: &[Token<'_>],
    subject_index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let Some(modifier_index) = previous_word_token(tokens, subject_index) else {
        return false;
    };
    if !only_whitespace_between(tokens, modifier_index, subject_index) {
        return false;
    }
    let Some(group) = nominal_group_from_start(tokens, modifier_index, 1) else {
        return false;
    };
    if group.head.token_index.get() != subject_index
        || resolve_nominal_group_roles(group, analyses_for_token).is_none()
    {
        return false;
    }
    let Some(preposition_index) = previous_word_token(tokens, modifier_index) else {
        return false;
    };
    only_whitespace_between(tokens, preposition_index, modifier_index)
        && crate::morph::is_known_russian_preposition(tokens[preposition_index].text)
}

/// OpenCorpora can assign a letter-like proper-name reading to a known
/// preposition, even when its preposition reading has been projected out.
/// A locally case-licensed nominal complement makes that supposed subject
/// ambiguous (e.g. "У дома сделали"). Do not claim a subject relation.
pub(crate) fn subject_candidate_has_prepositional_homonym(
    tokens: &[Token<'_>],
    subject: usize,
    predicate: usize,
    subject_readings: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    use crate::morph::{Grammeme, PartOfSpeech};
    if subject >= predicate
        || !crate::morph::is_known_russian_preposition(tokens[subject].text)
        || subject_readings.is_empty()
        || !subject_readings.iter().all(|a| {
            a.pos == PartOfSpeech::Noun
                && a.has_grammeme(Grammeme::ProperName)
                && a.has_grammeme(Grammeme::Indeclinable)
        })
        || !gap_blockers_after(tokens, subject).is_empty()
    {
        return false;
    }
    let Some(complement) = following_word_after_plain_gap(tokens, subject) else {
        return false;
    };
    if complement >= predicate {
        return false;
    }
    let nominal = crate::morph::prefer_project_analyses(analyses_for_token(complement))
        .into_iter()
        .filter(|a| matches!(a.pos, PartOfSpeech::Noun | PartOfSpeech::Pronoun))
        .collect::<Vec<_>>();
    !nominal.is_empty()
        && syntax_preposition_government_is_compatible(tokens[subject].text, &nominal)
}
