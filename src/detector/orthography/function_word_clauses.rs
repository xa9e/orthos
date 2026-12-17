//! Join only where both a governor and a compatible subordinate predicate
//! are present. In the opposite direction, show that «что» itself fills an
//! argument slot in a concessive clause. Neither test changes punctuation.

use super::{DetectorContext, Frame, has, noun_group};
use crate::morph::{
    Case, Gender, Grammeme, Mood, MorphAnalysis, MorphCompatibility, Number, PartOfSpeech as Pos,
    Person, Tense, VerbForm, gender_compatibility, subject_predicate_compatibility,
};

fn past(v: &MorphAnalysis) -> bool {
    v.pos == Pos::Verb
        && v.features.mood == Some(Mood::Indicative)
        && v.features.tense == Some(Tense::Past)
}

fn agrees(s: &MorphAnalysis, v: &MorphAnalysis) -> bool {
    if s.features.case != Some(Case::Nominative) {
        return false;
    }
    match s.pos {
        // Substantivized «все / всё» are stored as adjectival pronouns.
        Pos::Adjective if s.lemma == "весь" && s.has("Subx") => {
            s.features.number == v.features.number
                && s.features.number.is_some()
                && gender_compatibility(
                    s.features.number,
                    v.features.number,
                    s.features.gender,
                    v.features.gender,
                ) == MorphCompatibility::Compatible
        }
        // «ты пришёл» and «ты пришла» are both possible; «ты пришло» isn't.
        Pos::Pronoun
            if matches!(s.features.person, Some(Person::First | Person::Second))
                && s.features.number == Some(Number::Singular)
                && v.features.tense == Some(Tense::Past) =>
        {
            v.features.number == Some(Number::Singular)
                && matches!(
                    v.features.gender,
                    Some(Gender::Masculine | Gender::Feminine)
                )
        }
        Pos::Noun | Pos::Pronoun
            if s.pos == Pos::Noun || s.features.person.is_some() || s.lemma == "это" =>
        {
            subject_predicate_compatibility(s, v) == MorphCompatibility::Compatible
        }
        _ => false,
    }
}

// At most one adverbial or dative personal pronoun, then optional «не».
// In particular don't skip «ни» or an arbitrary word to find a predicate.
fn predicate_slot(ctx: &DetectorContext<'_>, start: usize) -> Option<usize> {
    let words = ctx.word_tokens();
    let modifier = has(ctx, start, |a| {
        (a.pos == Pos::Pronoun
            && a.features.person.is_some()
            && a.features.case == Some(Case::Dative))
            || (a.pos == Pos::Adverb && !a.has("Ques") && !a.has("Dmns"))
    });
    let next = start + usize::from(modifier);
    Some(next + usize::from(words.get(next)?.text == "не"))
}

fn compound(ctx: &DetectorContext<'_>, i: usize) -> bool {
    i >= 2
        && ctx.word_tokens()[i - 1].text == "того"
        && has(ctx, i - 2, |a| {
            a.pos == Pos::Preposition && matches!(a.lemma.as_str(), "для" | "вместо" | "ради")
        })
        && has(ctx, i - 1, |a| {
            a.lemma == "тот" && a.features.case == Some(Case::Genitive)
        })
}

// Do not extend this to verbs of knowledge, speech or deliberation:
// «я хочу знать, что бы ты выбрал» contains an indirect question.
fn volition(ctx: &DetectorContext<'_>, before: usize) -> Option<usize> {
    let conditional = ctx.word_tokens()[before].text == "бы";
    let governor = before.checked_sub(usize::from(conditional))?;
    has(ctx, governor, |v| {
        (v.pos == Pos::Verb
            && v.features.mood.is_some()
            && (!conditional || past(v))
            && matches!(
                v.lemma.as_str(),
                "хотеть"
                    | "хотеться"
                    | "захотеть"
                    | "желать"
                    | "пожелать"
                    | "просить"
                    | "попросить"
                    | "требовать"
                    | "потребовать"
                    | "настаивать"
                    | "добиться"
                    | "добиваться"
                    | "позаботиться"
            ))
            || (!conditional
                && v.pos == Pos::Predicative
                && matches!(v.lemma.as_str(), "надо" | "нужно" | "необходимо"))
    })
    .then_some(governor)
}

fn action(ctx: &DetectorContext<'_>, i: usize) -> Option<usize> {
    let before = i.checked_sub(1)?;
    if has(ctx, before, |v| {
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
        return Some(before);
    }
    // The matrix verb already has its own overt object. Do not match
    // pronominal antecedents, e.g. «взял то, что бы ты выбрал».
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
                        | "сделать"
                        | "создать"
                        | "оставить"
                )
        }) && noun_group(ctx, verb + 1, Case::Accusative, |n| {
            // These can introduce the content of an indirect question.
            !matches!(
                n.lemma.as_str(),
                "вопрос" | "задача" | "загадка" | "проблема" | "запрос"
            )
        }) == Some(before)
    })
}

pub(super) fn join(ctx: &DetectorContext<'_>, i: usize) -> Option<Frame> {
    let words = ctx.word_tokens();
    let before = i.checked_sub(1)?;
    let subject = i + 2;
    let compound = compound(ctx, i);
    // «для того чтобы» and «для того, чтобы» are both allowed.
    let comma_after = (!compound
        || ctx.text[words[before].span.end..words[i].span.start].starts_with(','))
    .then_some(before);
    let inf = predicate_slot(ctx, subject)?;
    let infinitive = has(ctx, inf, |v| {
        v.pos == Pos::Verb && v.features.verb_form == Some(VerbForm::Infinitive)
    });
    let first = if compound {
        i - 2
    } else if infinitive {
        action(ctx, i)?
    } else {
        volition(ctx, before)?
    };
    let (last, reading, explanation) = if infinitive {
        (
            inf,
            "purpose_infinitive",
            "Перед инфинитивом здесь нужен союз «чтобы». Он пишется слитно.",
        )
    } else {
        let predicate = predicate_slot(ctx, subject + 1)?;
        // With a comma, «того» can be the antecedent of an object
        // relative: «вместо того, что бы ты выбрал». A transitive reading
        // leaves that analysis open; don't decide by word order alone.
        if compound
            && comma_after.is_some()
            && has(ctx, predicate, |v| {
                past(v) && v.has_grammeme(Grammeme::Transitive)
            })
        {
            return None;
        }
        if !has(ctx, predicate, |v| {
            past(v) && has(ctx, subject, |s| agrees(s, v))
        }) {
            return None;
        }
        (
            predicate,
            "subordinate_past",
            "Здесь «чтобы» вводит придаточное предложение и пишется слитно.",
        )
    };
    Some(Frame {
        first,
        last,
        comma_after,
        replacement: "чтобы",
        reading,
        explanation,
    })
}

pub(super) fn split(ctx: &DetectorContext<'_>, i: usize) -> Option<Frame> {
    let words = ctx.word_tokens();
    let subject = i + 1;
    let ni = subject + usize::from(words.get(subject)?.text != "ни");
    let last = ni + 1;
    if words.get(ni)?.text != "ни"
        || !ctx.text[words.get(last)?.span.end..].starts_with(',')
        || !has(ctx, last, |v| {
            past(v)
                && if ni == subject {
                    // «что» as subject, or as object of an impersonal plural.
                    v.features.gender == Some(Gender::Neuter)
                        && matches!(
                            v.lemma.as_str(),
                            "случиться" | "произойти" | "приключиться" | "измениться"
                        )
                        || v.features.number == Some(Number::Plural)
                            && v.has_grammeme(Grammeme::Transitive)
                } else {
                    v.has_grammeme(Grammeme::Transitive) && has(ctx, subject, |s| agrees(s, v))
                }
        })
    {
        return None;
    }
    Some(Frame {
        first: i,
        last,
        comma_after: None,
        replacement: "что бы",
        reading: "concessive_pronoun",
        explanation: "В обороте «что бы … ни» местоимение «что» и частица «бы» пишутся раздельно.",
    })
}
