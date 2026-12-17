/// Bounded controller/target relation: at most two unambiguous intervening
/// particles or manner/time adverbs, never across punctuation or a line break.
/// The dependent spelling itself must resolve to a real inflected verb.
fn tsya_heuristic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    infinitive_triggers: &[String],
    finite_subjects: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let infinitive_triggers: HashSet<String> = infinitive_triggers.iter().map(|s| lower_ru(s)).collect();
    let finite_subjects: HashSet<String> = finite_subjects.iter().map(|s| lower_ru(s)).collect();
    let words = ctx.word_tokens();
    let mut out = Vec::new();

    let production = ctx.morph.has_large_opencorpora();
    for (index, (target, current)) in ctx.analysis.exact_word_keys().enumerate() {
        if !(current.ends_with("тся") || current.ends_with("ться"))
            || !target.text.chars().all(char::is_alphabetic)
            || ctx.analysis.is_metalinguistic_quote(target.span)
            || negation_protected(ctx, target.span)
            || crate::engine::chat_unsafe_word_edges(ctx.text, target.span)
        {
            continue;
        }
        let left = tsya_controller_index(ctx, words, index);
        if words.get(index + 1).is_some_and(|next| {
            lower_ru(next.text) == "ли" && tsya_plain_gap(ctx, target, next)
        }) {
            continue;
        }
        let legacy = left.and_then(|controller_index| {
            let controller = &words[controller_index];
            let scope = Span::new(controller.span.start, target.span.end);
            if ctx.analysis.span_overlaps_grammar_opaque(scope)
                || negation_protected(ctx, scope)
                || crate::engine::chat_unsafe_word_edges(ctx.text, scope)
            {
                return None;
            }
            let prev = lower_ru(controller.text);
            if current.ends_with("тся")
                && tsya_licenses_infinitive(ctx, controller, &prev, &infinitive_triggers)
            {
                let fixed = replace_suffix(current, "тся", "ться");
                tsya_candidate_is_infinitive(&fixed, ctx.morph).then_some(fixed)
            } else if current.ends_with("ться")
                && finite_subjects.contains(&prev)
                // "Что бояться?", "Кто учиться, кто работать?".
                && !matches!(prev.as_str(), "кто" | "что")
                && !tsya_has_following_predicate(ctx, words, index, &infinitive_triggers, false)
            {
                let fixed = replace_suffix(current, "ться", "тся");
                tsya_candidate_matches_subject(&prev, &fixed, ctx.morph).then_some(fixed)
            } else {
                None
            }
        });

        if production && let Some(issue) = tsya_review::suggest(
            rule, ctx, index, left, current, legacy.is_some(), &infinitive_triggers,
        ) {
            out.push(issue);
        } else if !production && let Some(fixed) = legacy {
            // A compact lexicon can still demonstrate the old heuristic,
            // but cannot authorize a contextual editor correction.
            out.push(mk_issue(rule, ctx, target.span, message.to_owned(),
                Some(match_case(target.text, &fixed))));
        }
    }

    Ok(out)
}

fn tsya_plain_gap(ctx: &DetectorContext<'_>, left: &Token<'_>, right: &Token<'_>) -> bool {
    let gap = &ctx.text[left.span.end..right.span.start];
    !gap.is_empty() && gap.len() <= 32
        && gap.chars().all(|ch| matches!(ch, ' ' | '\t' | '\u{a0}' | '\u{202f}'))
}

fn tsya_controller_index(ctx: &DetectorContext<'_>, words: &[Token<'_>], target: usize) -> Option<usize> {
    let mut right = target;
    for skipped in 0..=2 {
        let left = right.checked_sub(1)?;
        if !tsya_plain_gap(ctx, &words[left], &words[right]) {
            return None;
        }
        if !tsya_intervener(&lower_ru(words[left].text)) {
            return Some(left);
        }
        if skipped == 2 {
            return None;
        }
        right = left;
    }
    None
}

fn tsya_intervener(word: &str) -> bool {
    // Closed inventory: arbitrary adverbs, nouns, pronouns and conjunctions
    // can hide another clause or a competing syntactic relation.
    matches!(word, "не" | "бы" | "уже" | "ещё" | "еще" | "снова" | "вновь"
        | "заранее" | "наконец" | "постепенно" | "спокойно" | "самостоятельно"
        | "тщательно" | "автоматически" | "поскорее" | "серьёзно" | "серьезно"
        | "сначала" | "внимательно" | "немедленно" | "регулярно")
}

fn tsya_licenses_infinitive(
    ctx: &DetectorContext<'_>, controller: &Token<'_>, surface: &str,
    triggers: &HashSet<String>,
) -> bool {
    // Sentence-initial "может" can instead be a parenthetical with a
    // missing comma ("Может, случится чудо"). Do not guess which edit.
    if surface == "может" && crate::syntax::is_sentence_initial(
        ctx.tokens(), ctx.tokens().partition_point(|token| token.span.start < controller.span.start),
    ) {
        return false;
    }
    if triggers.contains(surface) {
        return true;
    }
    let readings = crate::morph::prefer_project_analyses(ctx.morph.analyze(controller.text));
    if surface == "может" && tsya_modal_subject_prefix(ctx, controller)
        && readings.iter().any(|analysis| {
            analysis.lemma == "мочь" && tsya_proven_finite_verb(analysis)
                && analysis.features.number == Some(crate::morph::Number::Singular)
                && analysis.features.person == Some(crate::morph::Person::Third)
        })
        && readings.iter().all(|analysis| {
            (analysis.lemma == "мочь" && tsya_proven_finite_verb(analysis))
                || (analysis.lemma == "может" && analysis.pos == crate::morph::PartOfSpeech::Conjunction)
        })
    {
        return true;
    }
    !readings.is_empty() && readings.iter().all(|analysis| {
        analysis.pos == crate::morph::PartOfSpeech::Verb
            && (tsya_proven_finite_verb(analysis)
                || analysis.features.verb_form == Some(crate::morph::VerbForm::Infinitive))
            && matches!(analysis.lemma.as_str(),
                "мочь" | "хотеть" | "решить" | "решать" | "начать" | "начинать"
                | "продолжать" | "продолжить" | "пытаться" | "попытаться"
                | "стараться" | "постараться" | "перестать" | "переставать"
                | "планировать" | "собираться" | "успеть" | "успевать"
                | "научиться" | "учиться" | "договориться" | "договариваться"
                | "привыкнуть" | "привыкать" | "удаться" | "приходиться")
    })
}

/// A same-line sentence-initial third-person pronoun licenses the modal
/// reading of "может" in the bounded unpunctuated prefix. A standalone
/// or adverb-led "может" retains the conjunction/parenthetical ambiguity.
fn tsya_modal_subject_prefix(ctx: &DetectorContext<'_>, controller: &Token<'_>) -> bool {
    use crate::morph::{Case, Number, PartOfSpeech};
    let tokens = ctx.tokens();
    let controller_index = tokens.partition_point(|token| token.span.start < controller.span.start);
    let Some(previous) = crate::syntax::previous_non_space_token(tokens, controller_index) else {
        return false;
    };
    let subject = &tokens[previous];
    subject.kind == TokenKind::Word
        && matches!(lower_ru(subject.text).as_str(), "он" | "она" | "оно" | "это")
        && tsya_plain_gap(ctx, subject, controller)
        && crate::syntax::is_sentence_initial(tokens, previous)
        && crate::morph::prefer_project_analyses(ctx.morph.analyze(subject.text)).iter().any(|a| {
            a.pos == PartOfSpeech::Pronoun
                && a.features.case == Some(Case::Nominative)
                && a.features.number == Some(Number::Singular)
        })
}

fn tsya_has_following_predicate(
    ctx: &DetectorContext<'_>, words: &[Token<'_>], target: usize,
    triggers: &HashSet<String>,
    unknown_infinitive: bool,
) -> bool {
    // A preposed infinitive is legitimate in "Он учиться не хочет".
    // Keep finite inference conservative when a later possible predicate exists.
    for (offset, pair) in words[target..].windows(2).enumerate() {
        if !tsya_plain_gap(ctx, &pair[0], &pair[1]) {
            // Contrastive infinitive coordination can cross its comma, but
            // an ordinary new clause with an explicit subject cannot.
            let gap = &ctx.text[pair[0].span.end..pair[1].span.start];
            let next = target + offset + 2;
            if gap.trim() == "," && !gap.contains(['\n', '\r'])
                && matches!(lower_ru(pair[1].text).as_str(), "а" | "но")
                && words.get(next).is_some_and(|token| lower_ru(token.text) == "не")
                && words.get(next + 1).is_some_and(|token| {
                    let readings = crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned());
                    readings.iter().any(|a| a.pos == crate::morph::PartOfSpeech::Verb
                        && a.features.verb_form == Some(crate::morph::VerbForm::Infinitive))
                })
                && tsya_plain_gap(ctx, &pair[1], &words[next])
                && tsya_plain_gap(ctx, &words[next], &words[next + 1])
            {
                return true;
            }
            break;
        }
        if offset >= 12 {
            // The local relation cannot establish the whole long clause.
            return true;
        }
        let word = &pair[1];
        if matches!(lower_ru(word.text).as_str(), "не" | "бы" | "ли")
            && words.get(target + offset + 2).is_none_or(|next| !tsya_plain_gap(ctx, word, next))
        {
            return true; // A delayed predicate may still be under composition.
        }
        if triggers.contains(&lower_ru(word.text)) {
            return true;
        }
        let readings = crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(word.text).into_owned());
        // «под собственным весом»: the short adjective homograph of
        // «весом» is not by itself a reason to retain a nonexistent infinitive.
        if unknown_infinitive && readings.iter().any(|a| a.pos == PartOfSpeech::Noun)
            && !readings.iter().any(|a| a.pos == PartOfSpeech::Verb)
        {
            continue;
        }
        if readings.iter().any(|a| a.pos == crate::morph::PartOfSpeech::Verb
            && a.features.verb_form != Some(crate::morph::VerbForm::Infinitive)
            || a.pos == crate::morph::PartOfSpeech::Predicative
            || a.pos == crate::morph::PartOfSpeech::Adjective
                && a.features.adjective_form == Some(crate::morph::AdjectiveForm::Short))
        {
            return true;
        }
        if readings.is_empty() {
            let lower = lower_ru(word.text);
            // Unknown finite-looking form or modal predicate: the dictionary
            // cannot rule out a delayed controller. Do not rewrite the infinitive.
            if matches!(lower.as_str(), "рад" | "рада" | "готов" | "готова" | "обязан" | "обязана" | "намерен" | "намерена" | "прочь")
                || ["л", "ла", "ло", "ли", "лся", "лась", "лось", "лись",
                    "ет", "ёт", "ит", "ут", "ют", "ат", "ят", "ется", "ётся", "ится", "утся", "ются", "атся", "ятся"]
                    .iter().any(|suffix| lower.ends_with(suffix))
            {
                return true;
            }
        }
    }
    false
}

fn tsya_candidate_is_infinitive(candidate: &str, morph: &dyn MorphAnalyzer) -> bool {
    crate::morph::prefer_project_analyses(morph.analyze(candidate))
        .iter()
        .any(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Verb
                && analysis.features.verb_form == Some(crate::morph::VerbForm::Infinitive)
        })
}

fn tsya_candidate_matches_subject(
    subject: &str,
    candidate: &str,
    morph: &dyn MorphAnalyzer,
) -> bool {
    let expected = match subject {
        "я" => (crate::morph::Person::First, crate::morph::Number::Singular),
        "ты" => (crate::morph::Person::Second, crate::morph::Number::Singular),
        "он" | "она" | "оно" | "кто" | "что" => {
            (crate::morph::Person::Third, crate::morph::Number::Singular)
        }
        "мы" => (crate::morph::Person::First, crate::morph::Number::Plural),
        "вы" => (crate::morph::Person::Second, crate::morph::Number::Plural),
        "они" => (crate::morph::Person::Third, crate::morph::Number::Plural),
        _ => return false,
    };
    crate::morph::prefer_project_analyses(morph.analyze(candidate))
        .iter()
        .any(|analysis| {
            tsya_proven_finite_verb(analysis)
                && analysis.features.mood != Some(crate::morph::Mood::Imperative)
                && analysis.features.person == Some(expected.0)
                && analysis.features.number == Some(expected.1)
        })
}


/// OpenCorpora VERB readings carry number and tense/mood but need not
/// carry a separate Finite tag. Missing form alone is not proof.
fn tsya_proven_finite_verb(analysis: &crate::morph::MorphAnalysis) -> bool {
    use crate::morph::{Mood, PartOfSpeech, VerbForm};
    analysis.pos == PartOfSpeech::Verb
        && match analysis.features.verb_form {
            Some(VerbForm::Finite) => true,
            None => analysis.features.number.is_some()
                && (analysis.features.tense.is_some()
                    || (analysis.features.mood == Some(Mood::Imperative)
                        && analysis.features.person.is_some())),
            _ => false,
        }
}


mod tsya_review {
    include!("tsya_review.rs");
}
