//! Real words on both sides of a possible boundary. The source spelling
//! alone is NEVER an error. Select an interpretation only when its dependents
//! or a governor in the original sentence support that reading. These are
//! bounded windows over raw dictionary forms, not a second parse of a repair.

use super::{DetectorContext, Issue, Rule, Span, match_case, mk_issue, negation_protected};
use crate::morph::{
    AdjectiveForm, Animacy, Case, Grammeme, Mood, MorphAnalysis, MorphCompatibility, Number,
    PartOfSpeech as Pos, VerbForm, gender_compatibility, subject_predicate_compatibility,
};
use crate::syntax::{
    DiagnosticConflict, DiagnosticFact, DiagnosticProof, DiagnosticProofKind, SyntaxConfidence,
};

struct Frame {
    first: usize,
    last: usize,
    comma_after: Option<usize>,
    replacement: &'static str,
    reading: &'static str,
    explanation: &'static str,
}

// The optional project supplement must not by itself prove any slot.
fn has(ctx: &DetectorContext<'_>, i: usize, matches: impl Fn(&MorphAnalysis) -> bool) -> bool {
    ctx.word_tokens().get(i).is_some_and(|t| {
        t.text.len() <= 64
            && ctx.analysis.raw_surface_readings(t.text).iter().any(|a| {
                a.is_opencorpora()
                    && !a.has_grammeme(Grammeme::ProperName)
                    && !a.has_grammeme(Grammeme::Abbreviation)
                    && matches(a)
            })
    })
}

fn noun_group(
    ctx: &DetectorContext<'_>,
    start: usize,
    case: Case,
    accepts: impl Fn(&MorphAnalysis) -> bool,
) -> Option<usize> {
    // One optional, fully agreeing adjective. Never skip an arbitrary token
    // to reach a convenient genitive, e.g. «в продолжении романа года».
    (start..=start + 1).find(|&head| {
        has(ctx, head, |n| {
            n.pos == Pos::Noun
                && n.features.case == Some(case)
                && n.features.animacy == Some(Animacy::Inanimate)
                && accepts(n)
                && (head == start
                    || has(ctx, start, |a| {
                        a.pos == Pos::Adjective
                            && a.features.adjective_form == Some(AdjectiveForm::Full)
                            && a.features.case == Some(case)
                            && a.features.number.is_some()
                            && a.features.number == n.features.number
                            // «тёплую» has no animacy tag; requiring one would
                            // discard the ordinary feminine accusative.
                            && a.features.animacy != Some(Animacy::Animate)
                            && gender_compatibility(a.features.number, n.features.number,
                                a.features.gender, n.features.gender) == MorphCompatibility::Compatible
                    }))
        })
    })
}

// Word windows omit digits. Permit exactly one separated, unsigned
// cardinal in the duration slot, not a range, date, identifier or newline.
const SPACE: [char; 3] = [' ', '\u{a0}', '\u{202f}'];
fn numeric_duration(gap: &str) -> Option<Number> {
    if gap.len() > 16 || !gap.starts_with(SPACE) || !gap.ends_with(SPACE) {
        return None;
    }
    let digits = gap.trim_matches(SPACE);
    if !(1..=3).contains(&digits.len())
        || digits.starts_with('0')
        || !digits.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    Some(if digits.ends_with('1') && !digits.ends_with("11") {
        Number::Singular
    } else {
        Number::Plural
    })
}

fn duration(ctx: &DetectorContext<'_>, start: usize) -> Option<usize> {
    let words = ctx.word_tokens();
    let digits =
        numeric_duration(&ctx.text[words[start - 1].span.end..words.get(start)?.span.start]);
    let count = has(ctx, start, |a| {
        a.pos == Pos::Numeral && a.features.case == Some(Case::Genitive)
    });
    if digits.is_some() && count {
        return None;
    }
    let required = digits.or(count.then_some(Number::Plural));
    noun_group(ctx, start + usize::from(count), Case::Genitive, |n| {
        (required.is_none() || n.features.number == required)
            && matches!(
                n.lemma.as_str(),
                "секунда"
                    | "минута"
                    | "час"
                    | "полчаса"
                    | "день"
                    | "сутки"
                    | "неделя"
                    | "месяц"
                    | "полугодие"
                    | "полгода"
                    | "год"
                    | "десятилетие"
                    | "век"
                    | "зима"
                    | "весна"
                    | "лето"
                    | "осень"
            )
    })
}

fn locative(v: &MorphAnalysis) -> bool {
    v.pos == Pos::Verb
        && v.features.mood == Some(Mood::Indicative)
        && matches!(
            v.lemma.as_str(),
            "виднеться"
                | "появиться"
                | "появляться"
                | "находиться"
                | "наблюдаться"
                | "скрываться"
                | "отражаться"
                | "лежать"
                | "стоять"
        )
}

fn outcome(v: &MorphAnalysis) -> bool {
    v.pos == Pos::Verb
        && v.features.mood == Some(Mood::Indicative)
        && matches!(
            v.lemma.as_str(),
            "задержаться"
                | "задерживаться"
                | "остановиться"
                | "прекратиться"
                | "закрыться"
                | "сломаться"
                | "сорваться"
                | "отмениться"
                | "отменить"
                | "перенести"
                | "закрыть"
                | "приостановить"
                | "остановить"
                | "отложить"
                | "обесточить"
                | "отключить"
        )
}

fn event(
    ctx: &DetectorContext<'_>,
    i: usize,
    head: usize,
    verb: fn(&MorphAnalysis) -> bool,
) -> Option<(usize, usize)> {
    // Postposed: immediately after the relevant finite verb. Fronted:
    // sentence-initial only, so «изменения в течение реки» isn't re-read
    // as a static location just because a later predicate fits.
    if i > 0 && has(ctx, i - 1, verb) {
        return Some((i - 1, head));
    }
    let words = ctx.word_tokens();
    if i > 0 && words[i - 1].span.end > ctx.analysis.sentence_containing(words[i].span)?.start {
        return None;
    }
    if has(ctx, head + 1, verb) {
        return Some((i, head + 1));
    }
    has(ctx, head + 1, |s| {
        s.pos == Pos::Noun
            && s.features.case == Some(Case::Nominative)
            && has(ctx, head + 2, |v| {
                verb(v) && subject_predicate_compatibility(s, v) == MorphCompatibility::Compatible
            })
    })
    .then_some((i, head + 2))
}

fn preposition(ctx: &DetectorContext<'_>, i: usize, second: &str) -> Option<Frame> {
    let start = i + 2;
    let (first, last, replacement, reading, explanation) = match second {
        "течении" | "продолжении" => (
            i,
            duration(ctx, start)?,
            if second == "течении" {
                "в течение"
            } else {
                "в продолжение"
            },
            "duration",
            "Если речь о промежутке времени, предлог пишется с «е» на конце.",
        ),
        "течение" => {
            let head = noun_group(ctx, start, Case::Genitive, |n| {
                matches!(n.lemma.as_str(), "река" | "ручей" | "речка" | "поток")
            })?;
            let (a, b) = event(ctx, i, head, locative)?;
            (
                a,
                b,
                "в течении",
                "water_location",
                "Здесь речь о месте в потоке воды. В предложном падеже у слова «течение» на конце «и».",
            )
        }
        "следствии" | "следствие" => {
            let head = noun_group(ctx, start, Case::Genitive, |n| {
                matches!(
                    n.lemma.as_str(),
                    "поломка"
                        | "неисправность"
                        | "непогода"
                        | "снегопад"
                        | "мороз"
                        | "ливень"
                        | "гололёд"
                        | "паводок"
                        | "наводнение"
                        | "ураган"
                        | "болезнь"
                        | "авария"
                        | "сбой"
                        | "ремонт"
                        | "отключение"
                )
            })?;
            let (a, b) = event(ctx, i, head, outcome)?;
            (
                a,
                b,
                "вследствие",
                "cause",
                "В значении «из-за» пишется «вследствие». Существительное в сочетании «в следствии по делу» пишется отдельно.",
            )
        }
        "счёт" | "счет" => {
            let governor = i.checked_sub(1)?;
            if !has(ctx, governor, |v| {
                v.pos == Pos::Verb
                    && matches!(
                        v.lemma.as_str(),
                        "договориться"
                            | "договариваться"
                            | "поговорить"
                            | "говорить"
                            | "побеседовать"
                            | "спросить"
                            | "спрашивать"
                            | "поинтересоваться"
                            | "посоветоваться"
                            | "уточнить"
                            | "уточнять"
                            | "позвонить"
                            | "звонить"
                    )
            }) {
                return None;
            }
            let head = noun_group(ctx, start, Case::Genitive, |n| {
                matches!(
                    n.lemma.as_str(),
                    "встреча"
                        | "поездка"
                        | "перенос"
                        | "сдача"
                        | "аренда"
                        | "работа"
                        | "вакансия"
                        | "отпуск"
                        | "ремонт"
                        | "доставка"
                        | "отправка"
                        | "отъезд"
                        | "расписание"
                        | "время"
                        | "дата"
                        | "срок"
                        | "заказ"
                        | "переезд"
                        | "покупка"
                        | "билет"
                        | "план"
                        | "бронь"
                        | "бронирование"
                        | "экзамен"
                        | "собеседование"
                        | "парковка"
                        | "жильё"
                )
            })?;
            (
                governor,
                head,
                "насчёт",
                "discussion_topic",
                "В значении «о чём-либо» пишется «насчёт». В сочетании «перевести на счёт» это существительное.",
            )
        }
        _ => return None,
    };
    Some(Frame {
        first,
        last,
        comma_after: None,
        replacement,
        reading,
        explanation,
    })
}

fn equivalent_object(ctx: &DetectorContext<'_>, i: usize) -> Option<Frame> {
    let words = ctx.word_tokens();
    let first = i.checked_sub(1)?;
    if words.get(i + 1)?.text != "что"
        || words.get(i + 2)?.text != "и"
        // A continuing clause («читал тоже, что и он уехал») admits
        // the ordinary particle; require a complete short comparison.
        || !ctx.text[words.get(i+3)?.span.end..].chars().next().is_none_or(|c| matches!(c, '.' | ',' | '!' | '?' | '…' | '»' | '”' | '"' | ';' | '\n' | '\r'))
        || !has(ctx, first, |v| {
            v.pos == Pos::Verb
                && v.has_grammeme(Grammeme::Transitive)
                && matches!(
                    v.lemma.as_str(),
                    "сделать"
                        | "делать"
                        | "купить"
                        | "покупать"
                        | "выбрать"
                        | "выбирать"
                        | "заказать"
                        | "взять"
                        | "брать"
                        | "получить"
                        | "приготовить"
                        | "надеть"
                        | "съесть"
                        | "читать"
                        | "прочитать"
                        | "изучать"
                        | "пить"
                )
        })
        || !has(ctx, i + 3, |a| {
            a.pos == Pos::Adverb
                || matches!(a.pos, Pos::Pronoun | Pos::Noun | Pos::Adjective)
                    && a.features.case == Some(Case::Nominative)
        })
    {
        return None;
    }
    Some(Frame {
        first,
        last: i + 3,
        comma_after: Some(i),
        replacement: "то же",
        reading: "identical_object",
        explanation: "В значении «то же самое» местоимение «то» с частицей «же» пишется раздельно.",
    })
}

fn purpose(ctx: &DetectorContext<'_>, i: usize) -> Option<Frame> {
    let before = i.checked_sub(1)?;
    let negative = ctx.word_tokens().get(i + 2)?.text == "не";
    let last = i + 2 + usize::from(negative);
    if !has(ctx, last, |v| {
        v.pos == Pos::Verb && v.features.verb_form == Some(VerbForm::Infinitive)
    }) {
        return None;
    }
    // Exclude indirect questions («не знаю, что бы купить») and free
    // relatives. Require an action of motion or an overt accusative object
    // of a concrete preventive action, not just a following infinitive.
    let first = if has(ctx, before, |v| {
        v.pos == Pos::Verb
            && v.features.mood.is_some()
            && matches!(
                v.lemma.as_str(),
                "прийти"
                    | "приехать"
                    | "прилететь"
                    | "приходить"
                    | "уйти"
                    | "выйти"
                    | "уехать"
                    | "подойти"
                    | "отойти"
                    | "вернуться"
                    | "зайти"
                    | "встать"
                    | "остановиться"
                    | "остаться"
            )
    }) {
        before
    } else if negative {
        (i.saturating_sub(3)..before).find(|&verb| {
            has(ctx, verb, |v| {
                v.pos == Pos::Verb
                    && v.features.mood.is_some()
                    && v.has_grammeme(Grammeme::Transitive)
                    && matches!(
                        v.lemma.as_str(),
                        "взять"
                            | "брать"
                            | "надеть"
                            | "принести"
                            | "купить"
                            | "закрыть"
                            | "открыть"
                            | "выключить"
                            | "включить"
                            | "сохранить"
                            | "поставить"
                            | "записать"
                            | "захватить"
                    )
            }) && noun_group(ctx, verb + 1, Case::Accusative, |_| true) == Some(before)
        })?
    } else {
        return None;
    };
    Some(Frame {
        first,
        last,
        comma_after: Some(before),
        replacement: "чтобы",
        reading: "purpose_infinitive",
        explanation: "Здесь инфинитив обозначает цель действия. Союз «чтобы» пишется слитно.",
    })
}

fn safe(ctx: &DetectorContext<'_>, frame: &Frame, scope: Span) -> bool {
    if scope.end - scope.start > 256
        || negation_protected(ctx, scope)
        || crate::engine::chat_unsafe_word_edges(ctx.text, scope)
        || ctx.analysis.span_overlaps_grammar_opaque(scope)
    {
        return false;
    }
    // A metalinguistic cue can precede the entire example, not the
    // governor: «фраза: “мы поговорили ...”». Don't silence quoted speech.
    if let Some((offset, mark)) =
        ctx.text[..scope.start]
            .char_indices()
            .rev()
            .take(96)
            .find(|&(_, c)| {
                matches!(
                    c,
                    '«' | '“' | '„' | '"' | '‘' | '»' | '”' | '’' | '\n' | '\r'
                )
            })
        && super::negation_quoted_example(&ctx.text[..offset + mark.len_utf8()])
    {
        return false;
    }
    let words = ctx.word_tokens();
    (frame.first..=frame.last).all(|n| {
        let word = &words[n];
        if !word.text.chars().enumerate().all(|(idx, c)| {
            matches!(c, 'а'..='я' | 'ё')
                || (n == frame.first && idx == 0 && matches!(c, 'А'..='Я' | 'Ё'))
        }) {
            return false;
        }
        if n == frame.first {
            return true;
        }
        let gap = &ctx.text[words[n - 1].span.end..word.span.start];
        let gap = if frame.comma_after == Some(n - 1) {
            let Some(gap) = gap.strip_prefix(',') else {
                return false;
            };
            gap
        } else {
            gap
        };
        (!gap.is_empty() && gap.len() <= 16 && gap.chars().all(|c| SPACE.contains(&c)))
            || (frame.reading == "duration"
                && n == frame.first + 2
                && numeric_duration(gap).is_some())
    })
}

pub(super) fn review(rule: &Rule, ctx: &DetectorContext<'_>, i: usize) -> Option<Issue> {
    let words = ctx.word_tokens();
    let token = &words[i];
    // A fast gate for the common case: no allocations, no extra lookups.
    let frame = match token.text {
        "в" | "В"
            if matches!(
                words.get(i + 1)?.text,
                "течении" | "течение" | "продолжении" | "следствии" | "следствие"
            ) =>
        {
            preposition(ctx, i, words[i + 1].text)?
        }
        "на" if matches!(words.get(i + 1)?.text, "счёт" | "счет") => {
            preposition(ctx, i, words[i + 1].text)?
        }
        "тоже" => equivalent_object(ctx, i)?,
        "что" if words.get(i + 1)?.text == "бы" => purpose(ctx, i)?,
        _ => return None,
    };
    let scope = Span::new(words[frame.first].span.start, words[frame.last].span.end);
    let last = if token.text == "тоже" { i } else { i + 1 };
    let span = Span::new(token.span.start, words[last].span.end);
    if !safe(ctx, &frame, scope)
        || !frame.replacement.split_whitespace().all(|form| {
            ctx.analysis
                .raw_surface_readings(form)
                .iter()
                .any(|a| a.is_opencorpora() && a.form == form)
        })
        || !ctx.morph.has_large_opencorpora()
    {
        return None;
    }
    let source = &ctx.text[span.start..span.end];
    let replacement = match frame.replacement.strip_prefix("в ") {
        Some(noun) => format!("{}{noun}", &ctx.text[span.start..words[last].span.start]),
        None => match_case(source, frame.replacement),
    };
    let mut issue = mk_issue(
        rule,
        ctx,
        span,
        format!("Возможно, здесь нужно «{replacement}»."),
        Some(replacement.clone()),
    );
    issue.suggestion = Some(format!("Заменить на «{replacement}»."));
    issue.explanation = Some(frame.explanation.to_owned());
    issue.proof = Some(
        DiagnosticProof::new(
            DiagnosticProofKind::LexicalConflict,
            SyntaxConfidence::Strong,
        )
        .for_fallback_review(scope, ctx.text)
        .with_fact(DiagnosticFact::new(
            "opencorpora_reading",
            frame.reading,
            Some(scope),
        ))
        .with_conflict(DiagnosticConflict {
            kind: "function_word_contrast".to_owned(),
            observed: vec![source.to_owned()],
            expected: vec![replacement],
            span,
        }),
    );
    Some(issue)
}
