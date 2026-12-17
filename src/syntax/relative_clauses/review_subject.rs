use crate::morph::{MorphCompatibility, Voice, subject_predicate_compatibility};

// A comma immediately before a local subject + verb is not evidence of
// coordinated antecedents: «Когда стемнело, мы заметили башню, которая …».
// Never look across it for an argument. A comma before a noun or adjective
// still blocks the attachment («мост, башня, которые …»).
fn starts_finite_clause(ctx: &AnalysisContext<'_>, first: usize, head: usize) -> bool {
    let raw = |i| ctx.analyses_for_token_index(TokenIndex::new(i));
    let verb = if raw(first).iter().any(|a| {
        a.pos == Pos::Pronoun
            && a.features.case == Some(Case::Nominative)
            && a.features.person.is_some()
    }) {
        first + 2
    } else {
        first
    };
    verb < head
        && analyses_prove_predicate(raw(verb))
        && raw(verb)
            .iter()
            .all(|a| a.pos == Pos::Verb && a.features.tense.is_some())
}

fn agreeing_passive(readings: &[MorphAnalysis], head: &MorphAnalysis) -> bool {
    readings.iter().any(|a| {
        a.is_opencorpora() && a.pos == Pos::Participle && a.features.voice == Some(Voice::Passive)
    }) && readings.iter().all(|a| {
        matches!(a.pos, Pos::Adjective | Pos::Participle)
            && a.features.adjective_form == Some(crate::morph::AdjectiveForm::Short)
            && subject_predicate_compatibility(head, a) == MorphCompatibility::Compatible
    })
}

// The particle reading of «было» and noun reading of «были» would block
// ordinary predicate search. Only skip an agreeing auxiliary if a second,
// independently agreeing short passive immediately follows it.
fn passive_auxiliary(
    ctx: &AnalysisContext<'_>,
    index: usize,
    head: &MorphAnalysis,
) -> Option<usize> {
    let tokens = ctx.tokens();
    let aux = following_word_after_plain_gap(tokens, index)?;
    let readings = ctx.analyses_for_token_index(TokenIndex::new(aux));
    let is_aux = |a: &MorphAnalysis| {
        a.pos == Pos::Verb
            && a.lemma == "быть"
            && a.features.tense.is_some()
            && subject_predicate_compatibility(head, a) == MorphCompatibility::Compatible
    };
    if !readings.iter().any(|a| a.is_opencorpora() && is_aux(a))
        || !readings
            .iter()
            .all(|a| matches!(a.pos, Pos::Noun | Pos::Particle) || is_aux(a))
    {
        return None;
    }
    let next = following_word_after_plain_gap(tokens, aux)?;
    agreeing_passive(ctx.analyses_for_token_index(TokenIndex::new(next)), head).then_some(aux)
}

fn adjunct_adverb(readings: &[MorphAnalysis]) -> bool {
    // «ночью» has an instrumental noun reading, not a second subject.
    readings
        .iter()
        .any(|a| a.is_opencorpora() && a.pos == Pos::Adverb)
        && readings.iter().all(|a| {
            a.pos == Pos::Adverb
                || (a.pos == Pos::Noun && a.features.case == Some(Case::Instrumental))
        })
}

// Require a complete short clause, not a fixed number of words or a verb
// anywhere to the right. Keep the evidence for ruling out a postposed
// subject inside the same editor proof as the head and the predicate.
fn subject_clause_end(
    ctx: &AnalysisContext<'_>,
    index: usize,
    auxiliary: Option<usize>,
    predicate: usize,
    head: &MorphAnalysis,
) -> Option<usize> {
    let raw = |i| ctx.analyses_for_token_index(TokenIndex::new(i));
    let preds = raw(predicate);
    if !raw(index)
        .iter()
        .any(|a| is_relative_pronoun_reading(a) && a.features.case == Some(Case::Nominative))
        || !(auxiliary.unwrap_or(index) + 2..predicate)
            .step_by(2)
            .all(|i| adjunct_adverb(raw(i)))
        || !preds
            .iter()
            .all(|p| subject_predicate_compatibility(head, p) == MorphCompatibility::Compatible)
    {
        return None;
    }
    let mut needs_object = false;
    if !agreeing_passive(preds, head) {
        let verb = preds
            .iter()
            .find(|a| a.is_opencorpora() && a.pos == Pos::Verb)?;
        if preds.iter().any(|a| a.lemma != verb.lemma)
            || relative_bare_frame(preds, &SYNTAX_VERB_GOVERNMENT) != RelativeBareFrame::Default
        {
            return None;
        }
        if relative_predicate_is_reliable_transitive(preds) {
            needs_object = true;
        } else if !relative_subject_predicate_is_reliable(preds) {
            return None;
        }
    }

    complete_relative_tail(ctx, predicate, needs_object)
}

// Both subject and object readings must consume the tail. In particular,
// «книгу, которую я помог купить» has a second governor, not an adjunct.
// A competing noun, conjunction, infinitive or unfinished PP vetoes proof.
fn complete_relative_tail(
    ctx: &AnalysisContext<'_>,
    start: usize,
    mut needs_object: bool,
) -> Option<usize> {
    let tokens = ctx.tokens();
    let raw = |i| ctx.analyses_for_token_index(TokenIndex::new(i));
    let limit = start + 2 * 6;
    let mut end = start;
    while let Some(next) = following_word_after_plain_gap(tokens, end) {
        if next > limit {
            return None;
        }
        if adjunct_adverb(raw(next)) {
            end = next;
        } else if crate::morph::is_known_russian_preposition(tokens[next].text) {
            let start = following_word_after_plain_gap(tokens, next)?;
            end = complement_end(ctx, start, limit, Some(tokens[next].text))?;
        } else if needs_object {
            end = complement_end(ctx, next, limit, None)?;
            needs_object = false;
        } else {
            return None;
        }
    }
    if needs_object
        || next_non_whitespace_index(tokens, end)
            .is_some_and(|i| !matches!(tokens[i].text, "," | "." | "!" | "?" | "…" | ";"))
    {
        return None;
    }
    Some(end)
}

// A noun inside a licensed PP can have a nominative homonym. For a bare
// direct object that homonym instead blocks the entire subject analysis.
// Require all modifiers and government on the *same* noun reading.
fn complement_end(
    ctx: &AnalysisContext<'_>,
    start: usize,
    limit: usize,
    prep: Option<&str>,
) -> Option<usize> {
    let raw = |i| ctx.analyses_for_token_index(TokenIndex::new(i));
    let mut noun = start;
    while noun <= limit
        && is_reliable_modifier(raw(noun))
        && !raw(noun).iter().any(is_relative_pronoun_reading)
    {
        noun = following_word_after_plain_gap(ctx.tokens(), noun)?;
    }
    if noun > limit
        // «над лесом»: the adverb homonym cannot satisfy the preposition.
        || !raw(noun).iter().all(|a| a.pos == Pos::Noun || (prep.is_some() && a.pos == Pos::Adverb))
        || (prep.is_none() && raw(noun).iter().any(is_subject_reading))
    {
        return None;
    }
    raw(noun)
        .iter()
        .any(|a| {
            a.is_opencorpora()
                && a.pos == Pos::Noun
                && a.agreement_signature().is_complete_for_adj_noun()
                && a.features.case.is_some_and(|case| match prep {
                    Some(p) => {
                        SYNTAX_PREPOSITION_GOVERNMENT.allows_case(p, case)
                            == MorphCompatibility::Compatible
                    }
                    None => case == Case::Accusative,
                })
                && (start..noun).step_by(2).all(|i| {
                    raw(i).iter().any(|m| {
                        // Accusative feminine/neuter modifiers do not
                        // encode animacy («новую заявку»).
                        let animate_form = a.features.case == Some(Case::Accusative)
                            && (a.features.number == Some(Number::Plural)
                                || a.features.gender == Some(Gender::Masculine));
                        (!animate_form
                            || (m.features.animacy.is_some() && a.features.animacy.is_some()))
                            && crate::morph::can_agree_as_adj_noun(m, a)
                    })
                })
        })
        .then_some(noun)
}
