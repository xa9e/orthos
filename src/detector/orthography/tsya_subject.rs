fn initial(ctx: &DetectorContext<'_>, i: usize) -> bool {
    let token = &ctx.word_tokens()[i];
    let before = ctx.text[..token.span.start].trim_end_matches([' ', '\t', '\u{a0}', '\u{202f}']);
    before.is_empty() || before.ends_with(['.', '?', '!', ';', '\n', '\r', '…'])
}

// Only a sentence-initial head, optionally with one agreeing modifier
// and one fronted adjunct. In «попросил ученика ...» or «в класс ...»
// the adjacent noun is not a subject, even if its accusative equals nom.
fn subject_start(ctx: &DetectorContext<'_>, i: usize, subject: &MorphAnalysis) -> Option<usize> {
    let words = ctx.word_tokens();
    let mut first = i;
    if subject.pos == PartOfSpeech::Noun
        && !initial(ctx, i)
        && i > 0
        && ctx
            .analysis
            .raw_surface_readings(words[i - 1].text)
            .iter()
            .any(|a| {
                a.is_opencorpora()
                    && a.pos == PartOfSpeech::Adjective
                    && a.features.case == Some(Case::Nominative)
                    && a.features.number == subject.features.number
                    && crate::morph::can_agree_as_adj_noun(a, subject)
            })
    {
        first -= 1;
    }
    if initial(ctx, first) {
        return Some(first);
    }
    let prev = first.checked_sub(1)?;
    if initial(ctx, prev)
        && matches!(
            lower_ru(words[prev].text).as_str(),
            "сегодня"
                | "завтра"
                | "вчера"
                | "скоро"
                | "теперь"
                | "сейчас"
                | "иногда"
                | "обычно"
        )
    {
        return Some(prev);
    }
    let prep = prev.checked_sub(1)?;
    if !initial(ctx, prep) {
        return None;
    }
    let case = match lower_ru(words[prep].text).as_str() {
        "до" | "после" | "с" | "у" => Case::Genitive,
        "к" => Case::Dative,
        "в" | "на" => Case::Prepositional,
        "через" => Case::Accusative,
        _ => return None,
    };
    ctx.analysis
        .raw_surface_readings(words[prev].text)
        .iter()
        .any(|a| a.is_opencorpora() && a.pos == PartOfSpeech::Noun && a.features.case == Some(case))
        .then_some(prep)
}

fn noun(a: &MorphAnalysis) -> bool {
    a.is_opencorpora()
        && a.pos == PartOfSpeech::Noun
        && a.features.case == Some(Case::Nominative)
        && a.features.number.is_some()
        && !a.has("Abbr")
        && !a.has("Init")
}

fn finite_subject(
    ctx: &DetectorContext<'_>,
    left: usize,
    index: usize,
    triggers: &HashSet<String>,
) -> Option<Frame> {
    let words = ctx.word_tokens();
    let cue = &words[left];
    let observed = ctx.analysis.raw_surface_readings(words[index].text);
    let unknown = observed.is_empty();
    let readings = ctx.analysis.raw_surface_readings(cue.text);

    // Inversion after a question word: a valid infinitive may itself head
    // the question («Когда встретиться?»), so only repair a nonexistent one.
    if unknown
        && matches!(
            lower_ru(cue.text).as_str(),
            "когда" | "где" | "куда" | "почему" | "как" | "откуда"
        )
        && (initial(ctx, left)
            || ctx.text[..cue.span.start]
                .trim_end_matches([' ', '\t'])
                .ends_with(','))
    {
        let next = words.get(index + 1)?;
        let number = ctx
            .analysis
            .raw_surface_readings(next.text)
            .iter()
            .find(|a| noun(a))?
            .features
            .number?;
        return Some(Frame {
            first: left,
            controller: index + 1,
            last: index + 1,
            number: Some(number),
        });
    }

    // A measure with a genitive dependent agrees with the head, not with
    // the adjacent noun: «стоимость билетов изменится». Do not extend
    // this to arbitrary noun + infinitive constructions («просьба ...»).
    let mut head = left;
    if left != 0
        && readings.iter().any(|a| {
            a.is_opencorpora()
                && a.pos == PartOfSpeech::Noun
                && a.features.case == Some(Case::Genitive)
        })
        && ctx
            .analysis
            .raw_surface_readings(words[left - 1].text)
            .iter()
            .any(|a| noun(a) && measure(&a.lemma))
    {
        head -= 1;
    }
    let heads = ctx.analysis.raw_surface_readings(words[head].text);
    let subject = heads.iter().find(|a| noun(a))?;
    let first = subject_start(ctx, head, subject)?;
    if !unknown {
        // Don't convert arbitrary infinitival complements or fragmentary
        // «ученик учиться [хочет]» into finite verbs during composition.
        if !measure(&subject.lemma)
            && (subject.features.animacy != Some(Animacy::Animate)
                || heads
                    .iter()
                    .any(|a| noun(a) && a.features.animacy != Some(Animacy::Animate)))
        {
            return None;
        }
        if !ctx.text[words[index].span.end..]
            .trim_start_matches([' ', '\t'])
            .starts_with(['.', '?', '!'])
            && !words
                .get(index + 1)
                .is_some_and(|next| tsya_plain_gap(ctx, &words[index], next))
        {
            return None;
        }
    }
    if tsya_has_following_predicate(ctx, words, index, triggers, unknown) {
        return None;
    }
    Some(Frame {
        first,
        controller: head,
        last: index,
        number: Some(subject.features.number?),
    })
}

fn measure(lemma: &str) -> bool {
    matches!(
        lemma,
        "число"
            | "количество"
            | "доля"
            | "сумма"
            | "уровень"
            | "объём"
            | "объем"
            | "скорость"
            | "стоимость"
            | "размер"
            | "площадь"
            | "цена"
            | "население"
    )
}
