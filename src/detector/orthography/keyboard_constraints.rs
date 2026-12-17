/// Evidence belongs to a single occurrence, never the cached spelling.
/// This relation cannot create a candidate or authorize an edit.
#[derive(Clone, Copy, Debug)]
struct KeyboardVerbContext {
    controller: Span,
    agreement: (crate::morph::Person, crate::morph::Number),
}

/// The caller checks the unknown target's lexical and casing guards. Require
/// an adjacent, independently known controller before doing any edit search.
fn keyboard_verb_context(ctx: &DetectorContext<'_>, index: usize) -> Option<KeyboardVerbContext> {
    use crate::morph::{Case, MorphAnalysis};

    let words = ctx.word_tokens();
    let target = words.get(index)?;
    let subject = words.get(index.checked_sub(1)?)?;
    let gap = &ctx.text[subject.span.end..target.span.start];
    if !matches!(
        subject.text,
        "я" | "Я"
            | "ты"
            | "Ты"
            | "он"
            | "Он"
            | "она"
            | "Она"
            | "оно"
            | "Оно"
            | "мы"
            | "Мы"
            | "вы"
            | "Вы"
            | "они"
            | "Они"
    ) || !(1..=32).contains(&gap.len())
        || !gap
            .chars()
            .all(|c| matches!(c, ' ' | '\t' | '\u{a0}' | '\u{202f}'))
        || !ctx.morph.has_large_opencorpora()
    {
        return None;
    }

    let scope = Span::new(subject.span.start, target.span.end);
    if negation_protected(ctx, scope)
        || keyboard_spelling_quotation(&ctx.text[..scope.start])
        || crate::engine::chat_unsafe_word_edges(ctx.text, scope)
        || keyboard_subject_is_contested(ctx, &words[..index - 1], subject)
    {
        return None;
    }
    let readings = ctx.analysis.raw_surface_readings(subject.text);
    if !readings.iter().any(MorphAnalysis::is_opencorpora) {
        return None;
    }
    // No selecting the first or the curated reading (e.g. «я» also has
    // initial readings). Duplicates may agree, but every reading must prove
    // the same complete subject signature.
    let agreement = unique_value(readings.iter().map(|a| {
        if a.pos != PartOfSpeech::Pronoun || a.features.case != Some(Case::Nominative) {
            return None;
        }
        a.features.person.zip(a.features.number)
    }))?;
    Some(KeyboardVerbContext {
        controller: subject.span,
        agreement,
    })
}

fn keyboard_spelling_quotation(prefix: &str) -> bool {
    let Some(before) = prefix.trim_end_matches([' ', '\t']).strip_suffix(['«', '“', '„', '"', '‘']) else {
        return false;
    };
    let cue = before.trim_end_matches([' ', '\t', ':'])
        .rsplit(|c: char| !c.is_alphabetic()).next().unwrap_or("");
    matches!(lower_ru(cue).as_str(), "пишется" | "написано" | "написан" | "написана")
}

/// «Петя и он», «она, он» and «про он» are not reliable single controllers.
/// Do not infer roles from another speculative correction in the document.
fn keyboard_subject_is_contested(
    ctx: &DetectorContext<'_>,
    before: &[Token<'_>],
    subject: &Token<'_>,
) -> bool {
    use crate::morph::Case;

    let Some(prev) = before.last() else {
        return false;
    };
    let gap = &ctx.text[prev.span.end..subject.span.start];
    if gap.contains(['\n', '\r']) || !matches!(gap.trim(), "" | "," | "+" | "/") {
        return false;
    }
    if prev.text.len() > 64 || matches!(gap.trim(), "+" | "/") {
        return true;
    }
    // Contrastive «а» is also indexed as an initial. In «…, а они»
    // the attached conjunction does not join a series of subjects.
    if matches!(prev.text, "а" | "А") {
        return false;
    }
    if matches!(
        lower_ru(prev.text).as_str(),
        "и" | "или" | "либо" | "ни" | "да" | "плюс"
    ) || crate::morph::is_known_russian_preposition(prev.text)
    {
        return true;
    }
    // A plain comma may instead begin another clause: «он пишкт, они пишкт».
    // Check the preceding word's original readings, not a repaired predicate.
    ctx.analysis
        .raw_surface_readings(prev.text)
        .iter()
        .any(|a| {
            (matches!(
                a.pos,
                PartOfSpeech::Noun | PartOfSpeech::Pronoun | PartOfSpeech::Numeral
            ) && a.features.case == Some(Case::Nominative))
                || (gap.trim().is_empty() && a.pos == PartOfSpeech::Verb && a.features.mood.is_some())
        })
}

impl KeyboardVerbContext {
    fn classify(
        &self,
        ctx: &DetectorContext<'_>,
        candidate: &str,
    ) -> crate::lexical_lattice::Support {
        let readings = ctx.analysis.raw_surface_readings(candidate);
        if !ctx.morph.has_large_opencorpora() {
            return crate::lexical_lattice::Support::Unknown;
        }
        self.verb_support(&readings)
    }

    fn verb_support(
        &self,
        readings: &[crate::morph::MorphAnalysis],
    ) -> crate::lexical_lattice::Support {
        use crate::lexical_lattice::Support::{Incompatible, Supported, Unknown};
        use crate::morph::{Grammeme, Mood, Tense, VerbForm};

        let mut dictionary = false;
        let mut compatible = false;
        let mut supported = false;
        for a in readings {
            let f = &a.features;
            // VERB in the release cache may lack an explicit finite tag.
            // Neither past tense nor an impersonal/imperative homograph is
            // negative evidence about person. Even one such reading blocks.
            if a.pos != PartOfSpeech::Verb
                || f.mood != Some(Mood::Indicative)
                || !matches!(f.tense, Some(Tense::Present | Tense::Future))
                || !matches!(f.verb_form, None | Some(VerbForm::Finite))
                || a.has_grammeme(Grammeme::Impersonal)
            {
                return Unknown;
            }
            let Some(pair) = f.person.zip(f.number) else {
                return Unknown;
            };
            // Match whole readings. First-singular + third-plural must
            // never manufacture a third-singular witness.
            dictionary |= a.is_opencorpora();
            if pair == self.agreement {
                compatible = true;
                supported |= a.is_opencorpora();
            }
        }
        if supported {
            Supported
        } else if dictionary && !compatible {
            Incompatible
        } else {
            // A supplement may veto rejection, but cannot establish support.
            Unknown
        }
    }
}

#[cfg(test)]
include!("keyboard_constraints_tests.rs");
