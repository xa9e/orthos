fn subordinator_boundary_is_nonactionable(
    ctx: &DetectorContext<'_>,
    marker: &Token<'_>,
) -> bool {
    match lower_ru(marker.text).as_str() {
        "чтобы" => marker_belongs_to_ne_to_chtoby(ctx, marker),
        "если" => {
            sentence_initial_chto_esli_question(ctx, marker)
                || subordinating_conjunction_junction_has_correlative_to(ctx, marker)
        }
        _ => false,
    }
}

fn marker_belongs_to_ne_to_chtoby(ctx: &DetectorContext<'_>, marker: &Token<'_>) -> bool {
    let Some(to_token) = previous_word_before_span(ctx, marker.span) else {
        return false;
    };
    if lower_ru(to_token.text) != "то"
        || !plain_same_line_gap(ctx.text, to_token.span.end, marker.span.start)
    {
        return false;
    }
    previous_word_before_span(ctx, to_token.span).is_some_and(|ne_token| {
        lower_ru(ne_token.text) == "не"
            && plain_same_line_gap(ctx.text, ne_token.span.end, to_token.span.start)
    })
}

fn sentence_initial_chto_esli_question(ctx: &DetectorContext<'_>, marker: &Token<'_>) -> bool {
    let Some(chto) = previous_word_before_span(ctx, marker.span) else {
        return false;
    };
    if lower_ru(chto.text) != "что" || !plain_same_line_gap(ctx.text, chto.span.end, marker.span.start)
    {
        return false;
    }
    let sentence = sentence_spans(ctx.text)
        .into_iter()
        .find(|sentence| sentence.start <= chto.span.start && marker.span.end <= sentence.end);
    let Some(sentence) = sentence else {
        return false;
    };
    if !ctx.text[sentence.start..sentence.end].contains('?') {
        return false;
    }
    let words_before_chto = ctx
        .word_tokens()
        .iter()
        .filter(|token| sentence.start <= token.span.start && token.span.end <= chto.span.start)
        .collect::<Vec<_>>();
    words_before_chto.is_empty()
        || (words_before_chto.len() == 1 && lower_ru(words_before_chto[0].text) == "а")
}

fn subordinating_conjunction_junction_has_correlative_to(
    ctx: &DetectorContext<'_>,
    marker: &Token<'_>,
) -> bool {
    let Some(chto) = previous_word_before_span(ctx, marker.span) else {
        return false;
    };
    if lower_ru(chto.text) != "что" || !plain_same_line_gap(ctx.text, chto.span.end, marker.span.start)
    {
        return false;
    }
    let Some(sentence) = sentence_spans(ctx.text)
        .into_iter()
        .find(|sentence| sentence.start <= marker.span.start && marker.span.end <= sentence.end)
    else {
        return false;
    };
    ctx.word_tokens().iter().any(|token| {
        marker.span.end <= token.span.start
            && token.span.end <= sentence.end
            && lower_ru(token.text) == "то"
            && ctx.text[marker.span.end..token.span.start].contains(',')
    })
}

fn plain_same_line_gap(text: &str, start: usize, end: usize) -> bool {
    start <= end
        && text[start..end].chars().all(char::is_whitespace)
        && !text[start..end].contains(['\n', '\r'])
}
