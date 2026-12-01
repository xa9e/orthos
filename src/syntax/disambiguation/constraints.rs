// Constraint-grammar style contextual disambiguation.
//
// Removes morphological readings that are impossible in their local context,
// before any fact layer or rule sees them. The engine is deliberately strict
// about when it may act:
//
// - the licensing token must be reliable (by unambiguous morphology or a
//   typed lexical/context capability) before it can eliminate neighbour readings;
// - a token never loses its last reading;
// - if no consistent combination exists at all (a real grammar error), the
//   engine does not prune — the error must stay visible to detectors;
// - every elimination is recorded as a typed `ReadingElimination` proof.
//
// Constraints run to a bounded fixpoint because one elimination can make a
// neighbouring token reliable enough to license the next elimination.

const MAX_DISAMBIGUATION_PASSES: usize = 3;

/// Runs all constraints over per-token reading sets (indexed by token index).
pub fn disambiguate_readings(
    tokens: &[Token<'_>],
    readings: &mut [Vec<crate::morph::MorphAnalysis>],
    prepositions: &crate::morph::PrepositionGovernmentRegistry,
    verbs: &crate::morph::VerbGovernmentRegistry,
    adjectives: &crate::morph::AdjectiveGovernmentRegistry,
) -> DisambiguationTrace {
    let mut trace = DisambiguationTrace::default();
    for _ in 0..MAX_DISAMBIGUATION_PASSES {
        let before = trace.eliminations.len();
        trace.passes += 1;
        apply_lowercase_common_noun_preference(tokens, readings, &mut trace);
        apply_preposition_constraints(tokens, readings, prepositions, &mut trace);
        apply_verb_case_government(tokens, readings, verbs, &mut trace);
        apply_adjective_case_government(tokens, readings, adjectives, &mut trace);
        apply_compound_numeral_case_agreement(tokens, readings, &mut trace);
        apply_numeral_case_number_government(tokens, readings, &mut trace);
        apply_modifier_head_agreement(tokens, readings, prepositions, &mut trace);
        apply_relative_pronoun_subject_projection(tokens, readings, &mut trace);
        apply_relative_pronoun_object_projection(tokens, readings, &mut trace);
        apply_subject_predicate_agreement(tokens, readings, &mut trace);
        if trace.eliminations.len() == before {
            break;
        }
    }
    trace
}

/// Removes readings matching `should_remove`, never the last one, and records
/// one `ReadingElimination` per removed reading.
#[allow(clippy::too_many_arguments)]
fn remove_readings(
    readings: &mut [Vec<crate::morph::MorphAnalysis>],
    token_index: usize,
    tokens: &[Token<'_>],
    trace: &mut DisambiguationTrace,
    constraint: DisambiguationConstraint,
    evidence_token_index: usize,
    should_remove: impl Fn(&crate::morph::MorphAnalysis) -> bool,
    explanation: impl Fn(&crate::morph::MorphAnalysis) -> String,
) {
    let bucket = &readings[token_index];
    let removable = bucket
        .iter()
        .filter(|analysis| should_remove(analysis))
        .count();
    if removable == 0 || removable == bucket.len() {
        return;
    }
    let (removed, kept): (Vec<_>, Vec<_>) = bucket
        .clone()
        .into_iter()
        .partition(|analysis| should_remove(analysis));
    for analysis in &removed {
        trace.eliminations.push(ReadingElimination {
            token_index: crate::analysis::TokenIndex::new(token_index),
            form: tokens[token_index].text.to_owned(),
            eliminated_lemma: analysis.lemma.clone(),
            eliminated_pos: analysis.pos,
            eliminated_features: analysis
                .features
                .raw_tags
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join("|"),
            constraint,
            evidence_token_index: crate::analysis::TokenIndex::new(evidence_token_index),
            evidence_form: tokens[evidence_token_index].text.to_owned(),
            explanation: explanation(analysis),
        });
    }
    readings[token_index] = kept;
}

/// A single line break may be a soft wrap; a blank line is a hard boundary.
fn disambiguation_whitespace_is_local(token: &Token<'_>) -> bool {
    if token.kind != TokenKind::Whitespace {
        return false;
    }
    let mut line_breaks = 0;
    let mut previous_cr = false;
    for ch in token.text.chars() {
        if ch == '\r' || (ch == '\n' && !previous_cr) {
            line_breaks += 1;
            if line_breaks >= 2 {
                return false;
            }
        }
        previous_cr = ch == '\r';
    }
    true
}

/// Next word token, adjacent across local whitespace only.
fn adjacent_word_index(tokens: &[Token<'_>], from: usize) -> Option<usize> {
    tokens
        .iter()
        .enumerate()
        .skip(from + 1)
        .find(|(_, token)| !disambiguation_whitespace_is_local(token))
        .filter(|(_, token)| token.kind == TokenKind::Word)
        .map(|(idx, _)| idx)
}

fn previous_adjacent_word_index(tokens: &[Token<'_>], from: usize) -> Option<usize> {
    tokens
        .iter()
        .enumerate()
        .take(from)
        .rev()
        .find(|(_, token)| !disambiguation_whitespace_is_local(token))
        .filter(|(_, token)| token.kind == TokenKind::Word)
        .map(|(idx, _)| idx)
}

fn is_full_modifier(analysis: &crate::morph::MorphAnalysis) -> bool {
    analysis.pos.can_modify_noun()
        && !matches!(
            analysis.features.adjective_form,
            Some(crate::morph::AdjectiveForm::Short)
        )
        && !matches!(
            analysis.features.degree,
            Some(crate::morph::Degree::Comparative)
        )
}

fn is_reliable_modifier(readings: &[crate::morph::MorphAnalysis]) -> bool {
    !readings.is_empty()
        && readings.iter().all(|analysis| {
            is_full_modifier(analysis) && analysis.agreement_signature().is_complete_for_adj_noun()
        })
}

fn is_reliable_noun(readings: &[crate::morph::MorphAnalysis]) -> bool {
    !readings.is_empty()
        && readings.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Noun
                && analysis.agreement_signature().is_complete_for_adj_noun()
        })
}

fn is_subject_reading(analysis: &crate::morph::MorphAnalysis) -> bool {
    matches!(
        analysis.pos,
        crate::morph::PartOfSpeech::Noun
            | crate::morph::PartOfSpeech::Pronoun
            | crate::morph::PartOfSpeech::Numeral
    ) && !matches!(analysis.features.case, Some(case) if case != crate::morph::Case::Nominative)
        && analysis.features.number.is_some()
}

fn is_predicate_reading(analysis: &crate::morph::MorphAnalysis) -> bool {
    analysis.supports_subject_predicate_agreement()
}
fn is_reliable_subject(readings: &[crate::morph::MorphAnalysis]) -> bool {
    !readings.is_empty() && readings.iter().all(is_subject_reading)
}

fn is_reliable_predicate(readings: &[crate::morph::MorphAnalysis]) -> bool {
    !readings.is_empty() && readings.iter().all(is_predicate_reading)
}

fn subject_predicate_pair_is_compatible(
    subject: &crate::morph::MorphAnalysis,
    predicate: &crate::morph::MorphAnalysis,
) -> bool {
    is_subject_reading(subject)
        && is_predicate_reading(predicate)
        && crate::morph::subject_predicate_agreement_check(subject, predicate).compatibility
            == crate::morph::MorphCompatibility::Compatible
}
