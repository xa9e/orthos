/// In “сервер, доступ к которому мы получили”, the noun and preposition
/// cannot govern the following subject. This is evidence for abstention
/// only, not a case correction, a possessive reading or an antecedent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NestedPrepositionalRelative {
    pub(crate) comma: crate::analysis::TokenIndex,
    pub(crate) fronted_nominal: crate::analysis::TokenIndex,
    pub(crate) preposition: crate::analysis::TokenIndex,
    pub(crate) relative_pronoun: crate::analysis::TokenIndex,
    pub(crate) subject: crate::analysis::TokenIndex,
    /// None for an unknown tail after a reviewed noun/preposition pair.
    pub(crate) predicate: Option<crate::analysis::TokenIndex>,
    pub(crate) expected_case: Option<crate::morph::Case>,
}

impl LinguisticFactStore<'_> {
    pub(crate) fn nested_prepositional_relative(
        &self,
        relative_index: usize,
    ) -> Option<NestedPrepositionalRelative> {
        contextual_nested_relative(
            self.tokens(),
            self.ambiguity(),
            self.islands(),
            relative_index,
        )
    }
}

fn contextual_nested_relative(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    islands: &SyntacticIslandMap,
    relative_index: usize,
) -> Option<NestedPrepositionalRelative> {
    let witness = nested_prepositional_relative(tokens, relative_index, |index| {
        ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index))
    })?;
    let end = witness.predicate.unwrap_or(witness.subject);
    islands
        .can_link_tokens(witness.comma.get(), end.get())
        .then_some(witness)
}

fn nested_prepositional_relative<R: AsRef<[crate::morph::MorphAnalysis]>>(
    tokens: &[Token<'_>],
    relative_index: usize,
    readings: impl Fn(usize) -> R,
) -> Option<NestedPrepositionalRelative> {
    use crate::analysis::TokenIndex;
    use crate::morph::{Case, PartOfSpeech};

    if tokens.get(relative_index)?.kind != TokenKind::Word
        || !readings(relative_index)
            .as_ref()
            .iter()
            .any(is_relative_pronoun_reading)
    {
        return None;
    }
    let preposition = previous_adjacent_word_index(tokens, relative_index)?;
    let prep = tokens[preposition].text;
    if !crate::morph::is_known_russian_preposition(prep) {
        return None;
    }
    let unknown_word = |index: usize| {
        readings(index).as_ref().is_empty()
            && tokens[index].text.chars().all(crate::text::is_cyrillic)
            && !is_coordination_conjunction(tokens[index].text)
            && !crate::morph::is_known_russian_preposition(tokens[index].text)
    };
    // A sparse dictionary may lack the single word before "о которой".
    // An OOV token here cannot establish noun government: require actual
    // subject/predicate evidence below, or an exact reviewed valency pair.
    let (comma, front) = fronted_nominal_before(tokens, preposition, &readings).or_else(|| {
        let word = previous_adjacent_word_index(tokens, preposition)?;
        let comma = previous_non_whitespace_index(tokens, word)?;
        (tokens[comma].text == "," && unknown_word(word)).then_some((comma, word))
    })?;
    let left = previous_non_whitespace_index(tokens, comma)?;
    if !readings(left)
        .as_ref()
        .iter()
        .any(|a| a.pos == PartOfSpeech::Noun)
    {
        return None;
    }

    let first = following_word_after_plain_gap(tokens, relative_index)?;
    let mut subject = first;
    for _ in 0..2 {
        let bucket = readings(subject);
        if bucket.as_ref().is_empty() || !bucket.as_ref().iter().all(is_full_modifier) {
            break;
        }
        subject = following_word_after_plain_gap(tokens, subject)?;
    }
    let subjects = readings(subject);
    if !is_reliable_subject(subjects.as_ref())
        || !subjects
            .as_ref()
            .iter()
            .all(|a| a.features.case == Some(Case::Nominative))
        || gap_has_newline(tokens, left, subject)
    {
        return None;
    }
    let predicate = bounded_relative_predicate(tokens, relative_index, &readings);
    if let Some(index) = predicate {
        let predicates = readings(index);
        if index <= subject
            || !subjects.as_ref().iter().all(|a| {
                predicates
                    .as_ref()
                    .iter()
                    .any(|p| subject_predicate_pair_is_compatible(a, p))
            })
        {
            return None;
        }
    } else {
        // An unknown verb is *not* a proven predicate. Only protect an
        // immediately adjacent subject when both the noun and preposition
        // match a reviewed frame and just one OOV word closes the clause.
        let tail = following_word_after_plain_gap(tokens, subject)?;
        let end = next_non_whitespace_index(tokens, tail)?;
        let key = morph_lookup_key(prep);
        if subject != first
            || !unknown_word(tail)
            || tokens[end].text != ","
            || gap_has_newline(tokens, subject, end)
            || !SYNTAX_NOUN_GOVERNMENT
                .lookup(tokens[front].text)
                .iter()
                .any(|entry| entry.preposition.as_deref() == Some(key.as_str()))
        {
            return None;
        }
    }
    Some(NestedPrepositionalRelative {
        comma: TokenIndex::new(comma),
        fronted_nominal: TokenIndex::new(front),
        preposition: TokenIndex::new(preposition),
        relative_pronoun: TokenIndex::new(relative_index),
        subject: TokenIndex::new(subject),
        predicate: predicate.map(TokenIndex::new),
        expected_case: relative_pronoun_unique_preposition_government_case(tokens, relative_index)
            .map(|(case, _, _)| case),
    })
}

fn suppress_nested_relative_government(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    islands: &SyntacticIslandMap,
    frames: &mut [GovernmentFrame<'_>],
) {
    for frame in frames.iter_mut().filter(|f| f.is_conflict()) {
        let governor = frame.governor.token_index.get();
        let preposition = match frame.kind {
            GovernmentFrameKind::Preposition => governor,
            GovernmentFrameKind::Noun => {
                let Some(index) = following_word_after_plain_gap(tokens, governor) else {
                    continue;
                };
                index
            }
            _ => continue,
        };
        // Never block the preposition's own local conflict with the relative.
        if let Some(relative) = following_word_after_plain_gap(tokens, preposition)
            && relative < frame.dependent.token_index.get()
            && let Some(witness) = contextual_nested_relative(tokens, ambiguity, islands, relative)
            && witness.subject == frame.dependent.token_index
            && (frame.kind != GovernmentFrameKind::Noun
                || witness.fronted_nominal == frame.governor.token_index)
        {
            frame.blockers.push(SuppressionReason::CompetingSubjectRole);
            finalize_government_frame_safety(frame);
        }
    }
}

#[cfg(test)]
mod nested_prepositional_relative_tests {
    use super::*;

    #[test]
    fn protect_only_the_crossing_subject_not_the_locally_governed_pronoun() {
        let morph = crate::morph::MorphLexicon::demo();
        for (text, subject, wrong_case) in [
            (
                "Сервер, доступ к которому мы получили, работает.",
                "мы",
                false,
            ),
            (
                "Сервер, доступ к которого мы получили, работает.",
                "мы",
                true,
            ),
            (
                "Система, отчёт о которой инженер проверил, обновилась.",
                "инженер",
                false,
            ),
        ] {
            let facts = LinguisticFactStore::new(text, &morph);
            let frames = facts.government_frames();
            let frame = frames
                .iter()
                .find(|f| f.dependent.token.text == subject)
                .expect(text);
            assert!(
                frame
                    .blockers
                    .contains(&SuppressionReason::CompetingSubjectRole),
                "{text}: {frame:?}"
            );
            assert!(!frame.is_conflict());
            assert_eq!(
                frames
                    .iter()
                    .any(|f| f.kind == GovernmentFrameKind::Preposition
                        && f.is_conflict()
                        && f.dependent.token.text == "которого"),
                wrong_case,
                "{text}"
            );
        }
    }

    #[test]
    fn a_preposition_alone_or_an_unproved_body_does_not_reserve_a_subject() {
        let morph = crate::morph::MorphLexicon::demo();
        for text in [
            "Сервер, к которому мы получили доступ.",
            "Система, отчёт о которой инженер.",
            "Система, отчёт о которой инженер, проверил документы.",
            "Система, отчёт о которой\nинженер проверил, обновилась.",
            "Система, отчёт о которой инженер и директор проверили, обновилась.",
        ] {
            let facts = LinguisticFactStore::new(text, &morph);
            let index = facts
                .tokens()
                .iter()
                .position(|t| t.text.starts_with("котор"))
                .unwrap();
            assert!(
                facts.nested_prepositional_relative(index).is_none(),
                "{text}"
            );
        }
    }
}
