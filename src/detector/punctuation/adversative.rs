fn adversative_conjunction_comma_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    conjunctions: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let conjunctions = conjunctions
        .iter()
        .map(|value| lower_ru(value))
        .collect::<HashSet<_>>();
    let sentences = ctx.analysis.sentences();
    let words = ctx.word_tokens();
    let mut out = Vec::new();

    for (index, token) in words.iter().enumerate() {
        if !conjunctions.contains(&lower_ru(token.text))
            || ctx.analysis.span_overlaps_technical(token.span)
            || is_inside_visible_markdown_punctuation_safe_zone(ctx.text, token.span.start)
        {
            continue;
        }
        let Some(sentence) = sentences
            .iter()
            .find(|span| span.start <= token.span.start && token.span.end <= span.end)
        else {
            continue;
        };
        if lower_ru(token.text) == "а"
            && !adversative_a_has_predicates_on_both_sides(ctx, sentence.start, sentence.end, token.span)
        {
            continue;
        }
        if !words[index + 1..]
            .iter()
            .any(|word| word.span.end <= sentence.end)
        {
            continue;
        }

        let left = &ctx.text[sentence.start..token.span.start];
        let trimmed_left = left.trim_end_matches([' ', '\t']);
        if trimmed_left.is_empty() || left[trimmed_left.len()..].contains(['\n', '\r']) {
            continue;
        }
        let Some(previous_char) = trimmed_left.chars().next_back() else {
            continue;
        };
        if !previous_char.is_alphanumeric()
            && !matches!(previous_char, ')' | ']' | '}' | '»' | '”' | '’')
        {
            continue;
        }

        let content_end = sentence.start + trimmed_left.len();
        let candidate = Span::new(content_end, token.span.start);
        if candidate.start >= candidate.end
            || ctx.text[candidate.start..candidate.end].contains(['\n', '\r'])
        {
            continue;
        }
        let mut issue = mk_issue(
            rule,
            ctx,
            candidate,
            message.to_owned(),
            Some(", ".to_owned()),
        );
        if let Some(link) = ctx
            .fact_store()
            .clause_coordination_links()
            .iter()
            .find(|link| link.conjunction.span == token.span && link.is_actionable())
        {
            issue.proof = Some(compound_coordination_proof(
                link,
                "missing_comma_before_adversative_coordination",
                candidate,
            ));
        }
        out.push(issue);
    }
    Ok(out)
}

fn adversative_a_has_predicates_on_both_sides(
    ctx: &DetectorContext<'_>,
    sentence_start: usize,
    sentence_end: usize,
    conjunction_span: Span,
) -> bool {
    let words = ctx.word_tokens();
    let left = words
        .iter()
        .rev()
        .filter(|token| token.span.start >= sentence_start && token.span.end <= conjunction_span.start)
        .take(8)
        .any(|token| token_proves_predicate(ctx, token));
    if !left {
        return false;
    }
    words
        .iter()
        .filter(|token| token.span.start >= conjunction_span.end && token.span.end <= sentence_end)
        .take(8)
        .any(|token| token_proves_predicate(ctx, token))
}

fn token_proves_predicate(ctx: &DetectorContext<'_>, token: &Token<'_>) -> bool {
    let analyses = ctx.analysis.raw_surface_readings(token.text).into_owned();
    !analyses.is_empty()
        && analyses
            .iter()
            .all(|analysis| analysis.supports_subject_predicate_agreement())
}


fn is_inside_visible_markdown_punctuation_safe_zone(text: &str, offset: usize) -> bool {
    if offset > text.len() || !text.is_char_boundary(offset) {
        return false;
    }
    let line_start = text[..offset].rfind('\n').map_or(0, |idx| idx + 1);
    let line_end = text[offset..]
        .find('\n')
        .map_or(text.len(), |idx| offset + idx);
    let line = &text[line_start..line_end];
    let leading = line.len() - line.trim_start().len();
    let trimmed = &line[leading..];
    if !trimmed.starts_with('>') {
        return is_inside_punctuation_safe_zone(text, offset);
    }
    let mut content_rel = leading;
    let bytes = line.as_bytes();
    while content_rel < line.len() {
        if bytes[content_rel] != b'>' {
            break;
        }
        content_rel += 1;
        if content_rel < line.len() && bytes[content_rel] == b' ' {
            content_rel += 1;
        }
    }
    let content_start = line_start + content_rel;
    if offset < content_start {
        return false;
    }
    is_inside_punctuation_safe_zone(
        &text[content_start..line_end],
        offset - content_start,
    )
}
