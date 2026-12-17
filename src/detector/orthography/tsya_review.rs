// A suffix swap alone is not evidence: an infinitive and a finite verb may
// both be real words. Establish the syntactic role, then verify the exact
// edited form and any competing analyses in the full dictionary.
use super::*;
use crate::morph::{AdjectiveForm, Animacy, Case, Mood, MorphAnalysis, Number, Person, VerbForm};
use crate::syntax::{
    DiagnosticConflict, DiagnosticFact, DiagnosticProof, DiagnosticProofKind, SyntaxConfidence,
};

struct Frame {
    first: usize,
    controller: usize,
    last: usize,
    // Infinitives have no number. A finite correction must be third-person
    // and agree with its nominative subject.
    number: Option<Number>,
}

impl Frame {
    fn infinitive(controller: usize, target: usize) -> Self {
        Self {
            first: controller.min(target),
            controller,
            last: controller.max(target),
            number: None,
        }
    }
}

pub(super) fn suggest(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    index: usize,
    left: Option<usize>,
    current: &str,
    legacy: bool,
    triggers: &HashSet<String>,
) -> Option<Issue> {
    let words = ctx.word_tokens();
    let target = &words[index];
    let (frame, fixed) = if current.ends_with("тся") {
        let frame = if legacy {
            Frame::infinitive(left?, index)
        } else {
            left.and_then(|i| governing_predicate(ctx, i, index))
                .or_else(|| postposed_predicate(ctx, index))?
        };
        (frame, replace_suffix(current, "тся", "ться"))
    } else {
        let frame = if legacy {
            let i = left?;
            let n = ctx
                .analysis
                .raw_surface_readings(words[i].text)
                .iter()
                .find(|a| {
                    a.is_opencorpora()
                        && a.pos == PartOfSpeech::Pronoun
                        && a.features.case == Some(Case::Nominative)
                        && a.features.person == Some(Person::Third)
                })?
                .features
                .number?;
            Frame {
                first: i,
                controller: i,
                last: index,
                number: Some(n),
            }
        } else {
            finite_subject(ctx, left?, index, triggers)?
        };
        (frame, replace_suffix(current, "ться", "тся"))
    };

    let scope = Span::new(words[frame.first].span.start, words[frame.last].span.end);
    if scope.end - scope.start > 320
        || negation_protected(ctx, scope)
        || keyboard_spelling_quotation(&ctx.text[..scope.start])
        || ctx.text[scope.end..].starts_with(['»', '”', '"', '’'])
        || crate::engine::chat_unsafe_word_edges(ctx.text, scope)
        || !words[frame.first..=frame.last]
            .windows(2)
            .all(|w| tsya_plain_gap(ctx, &w[0], &w[1]))
        || words[frame.first..=frame.last].iter().any(|word| {
            !word
                .text
                .chars()
                .all(|c| matches!(c, 'а'..='я' | 'ё' | 'А'..='Я' | 'Ё'))
                || match_case(word.text, &lower_ru(word.text)) != word.text
        })
    {
        return None;
    }

    let candidates = ctx.morph.analyze(&fixed);
    let form = candidates.iter().find(|a| {
        a.is_opencorpora()
            && match frame.number {
                None => infinitive(a),
                Some(number) => finite(a) && a.features.number == Some(number),
            }
    })?;
    // Never let a project supplement alone establish lexical identity or
    // hide a real alternative. E.g. «спится» and «спиться» are unrelated.
    if ctx
        .analysis
        .raw_surface_readings(target.text)
        .iter()
        .any(|a| {
            a.lemma != form.lemma
                || if frame.number.is_some() {
                    !infinitive(a)
                } else {
                    !finite(a)
                }
        })
    {
        return None;
    }

    let cue = &words[frame.controller];
    let replacement = match_case(target.text, &fixed);
    let (role, explanation) = if frame.number.is_some() {
        (
            "subject",
            "Глагол согласуется с подлежащим. В форме третьего лица перед «-ся» мягкий знак не пишется.",
        )
    } else {
        (
            "predicate",
            "Здесь нужен инфинитив: «что делать?» или «что сделать?». Перед «-ся» сохраняется мягкий знак.",
        )
    };
    let mut issue = mk_issue(
        rule,
        ctx,
        target.span,
        format!("Возможно, вы имели в виду «{replacement}»."),
        Some(replacement.clone()),
    );
    issue.explanation = Some(explanation.to_owned());
    issue.suggestion = Some(format!("Заменить «{}» на «{replacement}».", target.text));
    issue.proof = Some(
        DiagnosticProof::new(
            DiagnosticProofKind::LexicalConflict,
            SyntaxConfidence::Strong,
        )
        .for_editor_review(scope, ctx.text)
        .with_fact(DiagnosticFact::new(role, cue.text, Some(cue.span)))
        .with_fact(DiagnosticFact::new(
            "opencorpora_verb_lemma",
            &form.lemma,
            None,
        ))
        .with_conflict(DiagnosticConflict {
            kind: "reflexive_verb_soft_sign".to_owned(),
            expected: vec![replacement],
            observed: vec![target.text.to_owned()],
            span: target.span,
        }),
    );
    Some(issue)
}

fn infinitive(a: &MorphAnalysis) -> bool {
    a.pos == PartOfSpeech::Verb && a.features.verb_form == Some(VerbForm::Infinitive)
}

fn finite(a: &MorphAnalysis) -> bool {
    tsya_proven_finite_verb(a)
        && a.features.person == Some(Person::Third)
        && a.features.mood == Some(Mood::Indicative)
        && a.features.number.is_some()
}

include!("tsya_subject.rs");

// A few common controllers are homographs. Require an agreeing local
// subject before treating «может» as a modal, «начал» as a verb, etc.
fn governing_predicate(ctx: &DetectorContext<'_>, i: usize, target: usize) -> Option<Frame> {
    let words = ctx.word_tokens();
    let readings = ctx.analysis.raw_surface_readings(words[i].text);
    let mut frame = Frame::infinitive(i, target);
    if readings.iter().any(MorphAnalysis::is_opencorpora)
        && readings.iter().all(|a| {
            (tsya_proven_finite_verb(a)
                || infinitive(a)
                || (a.pos == PartOfSpeech::Verb
                    && a.features.mood == Some(Mood::Imperative)
                    && a.features.number.is_some()))
                && matches!(
                    a.lemma.as_str(),
                    "смочь"
                        | "хотеться"
                        | "захотеться"
                        | "предстоять"
                        | "прийтись"
                        | "намереваться"
                        | "попробовать"
                        | "постараться"
                        | "стараться"
                        | "попытаться"
                        | "успеть"
                        | "попросить"
                        | "просить"
                        | "отказаться"
                        | "отказываться"
                        | "обещать"
                        | "пообещать"
                        | "научиться"
                        | "помочь"
                        | "забыть"
                        | "забывать"
                )
        })
    {
        return Some(frame);
    }
    let predicate = readings.iter().find(|a| {
        a.is_opencorpora()
            && (tsya_proven_finite_verb(a) && matches!(a.lemma.as_str(), "мочь" | "начать")
                || a.pos == PartOfSpeech::Adjective
                    && a.features.adjective_form == Some(AdjectiveForm::Short)
                    && matches!(
                        a.lemma.as_str(),
                        "готовый" | "вынужденный" | "способный" | "рад"
                    )
                || a.pos == PartOfSpeech::Participle && a.has("PRTS") && a.lemma == "вынудить")
    })?;
    let s = tsya_controller_index(ctx, words, i)?;
    let subjects = ctx.analysis.raw_surface_readings(words[s].text);
    let subject = subjects.iter().find(|a| {
        (noun(a)
            || (a.is_opencorpora()
                && a.pos == PartOfSpeech::Pronoun
                && a.features.case == Some(Case::Nominative)))
            && a.features.number == predicate.features.number
            && predicate
                .features
                .person
                .is_none_or(|p| a.features.person.unwrap_or(Person::Third) == p)
            && (predicate.features.gender.is_none()
                || a.features.gender.is_none()
                || predicate.features.gender == a.features.gender)
    })?;
    frame.first = subject_start(ctx, s, subject)?;
    Some(frame)
}

// Initial infinitive as subject, not a finite predicate with an adverb.
// «Умывается поздно» is fine; «Умываться никогда не поздно» has a
// predicative construction. Don't cross the end of the short clause.
fn postposed_predicate(ctx: &DetectorContext<'_>, index: usize) -> Option<Frame> {
    let words = ctx.word_tokens();
    if !initial(ctx, index) {
        return None;
    }
    let mut i = index + 1;
    let first = lower_ru(words.get(i)?.text);
    let temporal = matches!(first.as_str(), "никогда" | "ещё" | "еще");
    if temporal {
        i += 1;
    }
    let negative = lower_ru(words.get(i)?.text) == "не";
    if negative {
        i += 1;
    }
    let predicate = words.get(i)?;
    let cue = lower_ru(predicate.text);
    if !(matches!(
        cue.as_str(),
        "надо" | "нужно" | "можно" | "нельзя" | "необходимо"
    ) || (temporal && negative && matches!(cue.as_str(), "поздно" | "стыдно")))
        || !ctx
            .analysis
            .raw_surface_readings(predicate.text)
            .iter()
            .any(|a| a.is_opencorpora() && (a.pos == PartOfSpeech::Predicative || a.has("Prdx")))
    {
        return None;
    }
    let after = ctx.text[predicate.span.end..].trim_start_matches([' ', '\t']);
    (after.is_empty() || after.starts_with(['.', '?', '!'])).then_some(Frame::infinitive(i, index))
}
