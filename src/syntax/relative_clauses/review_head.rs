struct Antecedent<'a> {
    first: usize,
    reading: &'a MorphAnalysis,
    matrix: bool,
}

// A proved [subject + finite verb + NP] closes the antecedent search.
// In «редактор проверил новую заявку, ...» the preverbal noun is
// neither a modifier of заявка nor part of an asyndetic noun list.
// Do not cross a bare noun, infinitive or PP on the way to the verb.
fn matrix_start(ctx: &AnalysisContext<'_>, verb: usize) -> Option<usize> {
    let tokens = ctx.tokens();
    let raw = |i| ctx.analyses_for_token_index(TokenIndex::new(i));
    let mut subject = previous_adjacent_word_index(tokens, verb)?;
    for _ in 0..2 {
        if !adjunct_adverb(raw(subject)) {
            break;
        }
        subject = previous_adjacent_word_index(tokens, subject)?;
    }
    if previous_adjacent_word_index(tokens, subject)
        .is_some_and(|p| crate::morph::is_known_russian_preposition(tokens[p].text))
    {
        return None;
    }
    raw(subject)
        .iter()
        .any(|s| {
            s.is_opencorpora()
                && matches!(s.pos, Pos::Noun | Pos::Pronoun)
                && s.features.case == Some(Case::Nominative)
                && raw(verb).iter().all(|p| subject_agrees(s, p))
        })
        .then_some(subject)
}

// No attachment based on the gender of a possibly erroneous relative.
// Exclude coordination, possessive chains and competing bare nominals.
// A pre-verbal PP cannot supply the post-verbal core argument.
fn unique_head<'a>(
    ctx: &'a AnalysisContext<'_>,
    head: usize,
    relative: usize,
) -> Option<Antecedent<'a>> {
    let tokens = ctx.tokens();
    let raw = |i| ctx.analyses_for_token_index(TokenIndex::new(i));
    let mut group = head;
    for _ in 0..3 {
        let Some(i) = previous_adjacent_word_index(tokens, group) else {
            break;
        };
        if !is_reliable_modifier(raw(i)) || raw(i).iter().any(is_relative_pronoun_reading) {
            break;
        }
        group = i;
    }
    let previous = previous_adjacent_word_index(tokens, group);
    // Partitive selectors and comitatives may supply the antecedent
    // themselves. «Каждый из ...» and «мы с ...» do not license
    // retargeting the relative to the adjacent genitive/instrumental.
    if let Some(prep) = previous
        && let Some(selector) = previous_adjacent_word_index(tokens, prep)
        && match lower_ru(tokens[prep].text).as_str() {
            "из" | "изо" | "среди" | "средь" => raw(selector).iter().any(|a| {
                is_full_modifier(a) || matches!(a.pos, Pos::Noun | Pos::Pronoun | Pos::Numeral)
            }),
            "с" | "со" => raw(selector).iter().any(is_subject_reading),
            _ => false,
        }
    {
        return None;
    }
    let matrix = previous
        .filter(|&i| {
            analyses_prove_predicate(raw(i))
                && raw(i)
                    .iter()
                    .all(|a| a.pos == Pos::Verb && a.features.tense.is_some())
                && !verb_is_immediately_negated(tokens, i)
        })
        .and_then(|i| {
            matrix_start(ctx, i).or_else(|| {
                // Inversion: «у дороги стояла старая башня». The
                // intransitive verb agrees with the postposed nominative.
                (relative_subject_predicate_is_reliable(raw(i))
                    && raw(head).iter().any(|n| {
                        n.is_opencorpora()
                            && n.pos == Pos::Noun
                            && n.features.case == Some(Case::Nominative)
                            && raw(i).iter().all(|v| subject_agrees(n, v))
                    }))
                .then_some(i)
            })
        });
    let first = match matrix {
        Some(subject) => subject,
        None => unambiguous_prefix(ctx, head)?,
    };
    if previous_non_whitespace_index(tokens, first)
        .is_some_and(|i| tokens[i].kind == TokenKind::Number)
    {
        return None;
    }
    // Only a locally proved core position can exclude singular genitive
    // homonyms of plural nominative/accusative (e.g. "прислали открытки").
    let nominative =
        previous.is_some_and(|i| matches!(tokens[i].text, "это" | "Это") || matrix == Some(i));
    let core = previous.is_some_and(|i| {
        !verb_is_immediately_negated(tokens, i)
            && raw(i).iter().any(|a| {
                a.is_opencorpora()
                    && a.pos == Pos::Verb
                    && a.has_grammeme(Grammeme::Transitive)
                    && a.features.tense.is_some()
            })
            && raw(i).iter().all(|a| a.pos == Pos::Verb)
            && relative_bare_frame(raw(i), &SYNTAX_VERB_GOVERNMENT) == RelativeBareFrame::Default
    });
    // A transfer/consumption verb may license a partitive even in
    // an affirmative clause (купил рыбы, которую...). Preserve a
    // supported singular unless a reviewed non-partitive frame rules
    // it out. Never prefer a plural based on transitivity alone.
    if core
        && raw(head).iter().any(|h| {
            h.pos == Pos::Noun
                && h.features.case == Some(Case::Genitive)
                && h.features.number == Some(Number::Singular)
                && raw(relative).iter().any(|r| {
                    r.features.number == h.features.number && r.features.gender == h.features.gender
                })
        })
        && !raw(previous?)
            .iter()
            .filter(|a| a.features.tense.is_some())
            .all(|a| {
                matches!(
                    a.lemma.as_str(),
                    "найти"
                        | "обнаружить"
                        | "выявить"
                        | "заметить"
                        | "проверить"
                        | "осмотреть"
                        | "прочитать"
                        | "исправить"
                )
            })
    {
        return None;
    }
    let mut heads = raw(head).iter().filter(|a| {
        a.is_opencorpora()
            && a.pos == Pos::Noun
            && (group..head).step_by(2).all(|i| {
                raw(i)
                    .iter()
                    .any(|m| crate::morph::can_agree_as_adj_noun(m, a))
            })
            && (!nominative || a.features.case == Some(Case::Nominative))
            && (!core || matches!(a.features.case, Some(Case::Nominative | Case::Accusative)))
    });
    let selected = heads.next()?;
    if selected.has_grammeme(Grammeme::ProperName)
        || crate::morph::is_common_gender_person(selected)
        || heads.any(|a| {
            a.lemma != selected.lemma
                || a.features.number != selected.features.number
                || a.features.gender != selected.features.gender
                || a.features.animacy != selected.features.animacy
        })
    {
        return None;
    }
    // The matrix boundary excludes a second noun *inside* the object NP.
    // It does not force a following relative to attach to that NP rather
    // than to the matrix subject («система описывает параметры, для которой …»).
    let agrees_with_observed = |a: &MorphAnalysis| {
        raw(relative).iter().any(|r| {
            is_relative_pronoun_reading(r)
                && r.features.number.is_some()
                && r.features.number == a.features.number
                && (r.features.number == Some(Number::Plural)
                    || (r.features.gender.is_some() && r.features.gender == a.features.gender))
        })
    };
    // A preposition already fixes the local role, so gender/number is the
    // only evidence separating these two attachments. With a bare relative,
    // the local predicate or object slot can distinguish them independently.
    if previous_adjacent_word_index(tokens, relative)
        .is_some_and(|p| crate::morph::is_known_russian_preposition(tokens[p].text))
        && !agrees_with_observed(selected)
        && matrix.is_some_and(|subject| {
            subject < head
                && raw(subject).iter().any(|a| {
                    a.is_opencorpora()
                        && matches!(a.pos, Pos::Noun | Pos::Pronoun)
                        && a.features.case == Some(Case::Nominative)
                        && agrees_with_observed(a)
                })
        })
    {
        return None;
    }
    Some(Antecedent {
        first,
        reading: selected,
        matrix: matrix.is_some(),
    })
}

// Without an independent finite frame every bare noun is a competitor.
fn unambiguous_prefix(ctx: &AnalysisContext<'_>, head: usize) -> Option<usize> {
    let tokens = ctx.tokens();
    let raw = |i| ctx.analyses_for_token_index(TokenIndex::new(i));
    let mut first = head;
    let mut has_predicate = false;
    for _ in 0..6 {
        let Some(i) = previous_adjacent_word_index(tokens, first) else {
            break;
        };
        first = i;
        if is_coordination_conjunction(tokens[i].text)
            || raw(i).iter().any(|a| a.pos == Pos::Numeral)
        {
            return None;
        }
        if crate::morph::is_known_russian_preposition(tokens[i].text) {
            continue;
        }
        if raw(i).iter().any(|a| a.pos == Pos::Noun)
            && !matches!(tokens[i].text, "Я" | "я")
            && !(has_predicate
                && previous_adjacent_word_index(tokens, i)
                    .is_some_and(|p| crate::morph::is_known_russian_preposition(tokens[p].text)))
        {
            return None;
        }
        has_predicate |= analyses_prove_predicate(raw(i));
    }
    Some(first)
}
