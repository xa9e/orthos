fn mk_issue(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    span: Span,
    message: String,
    replacement: Option<String>,
) -> Issue {
    Issue {
        rule_id: rule.id.clone(),
        severity: rule.severity,
        message,
        span,
        start: ctx.line_index.position(span.start),
        end: ctx.line_index.position(span.end),
        replacement,
        alternatives: Vec::new(),
        suggestion: rule.suggestion.clone(),
        explanation: rule.explanation.clone(),
        source_refs: rule.source_refs.clone(),
        excerpt: ctx.line_index.excerpt(span),
        proof: None,
    }
}

fn regex_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    pattern: &str,
    message: &str,
    replacement: Option<&str>,
) -> Result<Vec<Issue>> {
    let compiled;
    let re = match ctx.analysis.prepared_rules().and_then(|rules| rules.regex(pattern)) {
        Some(regex) => regex,
        None => {
            compiled = Regex::new(pattern).with_context(|| format!("bad regex in rule `{}`", rule.id))?;
            &compiled
        }
    };
    Ok(re
        .find_iter(ctx.text)
        .filter(|m| {
            !ctx.analysis.is_metalinguistic_quote(Span::new(m.start(), m.end()))
        })
        .map(|m| {
            mk_issue(
                rule,
                ctx,
                Span::new(m.start(), m.end()),
                message.to_owned(),
                replacement.map(str::to_owned),
            )
        })
        .collect())
}

fn multiple_spaces_detector(rule: &Rule, ctx: &DetectorContext<'_>, message: &str, replacement: &str) -> Result<Vec<Issue>> {
    Ok(MULTI_SPACE_RE
        .find_iter(ctx.text)
        .filter(|m| {
            let span = Span::new(m.start(), m.end());
            !ctx.analysis.span_overlaps_technical(span)
                && !is_markdown_structural_indentation(ctx.text, span)
        })
        .map(|m| mk_issue(rule, ctx, Span::new(m.start(), m.end()), message.to_owned(), Some(replacement.to_owned())))
        .collect())
}

fn no_whitespace_before_punctuation_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    punctuation: &str,
    message: &str,
) -> Result<Vec<Issue>> {
    let tokens = ctx.tokens();
    let punct: HashSet<char> = punctuation.chars().collect();
    let mut out = Vec::new();

    for window in tokens.windows(2) {
        let [ws, mark] = window else { continue; };
        if ws.kind == TokenKind::Whitespace
            && mark.kind == TokenKind::Punctuation
            && mark.text.chars().all(|c| punct.contains(&c))
            && !ws.text.contains('\n')
        {
            let candidate = Span::new(ws.span.start, mark.span.end);
            if ctx.analysis.span_overlaps_technical(candidate) {
                continue;
            }
            out.push(mk_issue(
                rule,
                ctx,
                candidate,
                message.to_owned(),
                Some(mark.text.to_owned()),
            ));
        }
    }

    Ok(out)
}

fn missing_whitespace_after_punctuation_detector(rule: &Rule, ctx: &DetectorContext<'_>, message: &str) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for (idx, ch) in ctx.text.char_indices() {
        if !is_punctuation_requiring_space_after(ch) {
            continue;
        }
        let after_idx = idx + ch.len_utf8();
        let Some((next_idx, next_ch)) = char_after(ctx.text, after_idx) else { continue; };
        if next_ch.is_whitespace() || is_closing_punctuation(next_ch) || is_punctuation_requiring_space_after(next_ch) {
            continue;
        }
        if matches!(ch, '.' | ',') && numeric_separator_context(ctx.text, idx, next_idx) {
            continue;
        }
        if ch == '.' && abbreviation_context(ctx.text, idx, next_idx) {
            continue;
        }
        if ctx.analysis.offset_in_technical(idx) || ctx.analysis.offset_in_technical(next_idx) {
            continue;
        }
        if next_ch.is_alphanumeric() || has_cyrillic(&next_ch.to_string()) {
            out.push(mk_issue(
                rule,
                ctx,
                Span::new(next_idx, next_idx + next_ch.len_utf8()),
                message.to_owned(),
                Some(format!(" {next_ch}")),
            ));
        }
    }
    Ok(out)
}

fn missing_sentence_terminal_detector(rule: &Rule, ctx: &DetectorContext<'_>, message: &str, replacement: &str) -> Result<Vec<Issue>> {
    let document = ctx.text.trim_end();
    let trimmed = trim_trailing_markdown_structural_tail(document);
    let has_structural_tail = trimmed.len() < document.len();
    if trimmed.is_empty()
        || text_has_sentence_terminal(trimmed)
        || (has_structural_tail && trimmed.ends_with(':'))
    {
        return Ok(Vec::new());
    }
    let span = Span::new(trimmed.len(), trimmed.len());
    Ok(vec![mk_issue(rule, ctx, span, message.to_owned(), Some(replacement.to_owned()))])
}

fn text_has_sentence_terminal(text: &str) -> bool {
    text.chars()
        .rev()
        .find(|character| !matches!(character, '»' | '”' | '’' | '"' | ')' | ']' | '}'))
        .is_some_and(|character| matches!(character, '.' | '!' | '?' | '…'))
}

fn sentence_initial_lowercase_detector(rule: &Rule, ctx: &DetectorContext<'_>, message: &str) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    let tokens = ctx.tokens();

    let sentences = ctx.analysis.sentences();
    for (sentence_index, sentence) in sentences.iter().enumerate() {
        let first = tokens.partition_point(|token| token.span.start < sentence.start);
        let Some(token) = tokens[first..].iter()
            .take_while(|token| token.span.start < sentence.end)
            .find(|token| matches!(token.kind, TokenKind::Word | TokenKind::Number))
        else {
            continue;
        };

        // A sentence may begin with a numeral ("57 задач осталось").
        // The subsequent word is not sentence-initial.
        if token.kind == TokenKind::Number
            || is_pure_latin_word(token.text)
            || ctx.analysis.span_overlaps_technical(token.span)
            || is_markdown_fragment_line_at(ctx.text, token.span.start)
        {
            continue;
        }
        let Some(first_char) = token.text.chars().next() else {
            continue;
        };
        if !first_char.is_lowercase() {
            continue;
        }

        if sentence_index > 0
            && token.span.start == sentence.start
            && sentence_initial_line_continuation_is_plausible(
                ctx, sentences[sentence_index - 1].start, sentence.start,
            )
        {
            continue;
        }

        let replacement: String = first_char.to_uppercase().collect();
        out.push(mk_issue(
            rule,
            ctx,
            Span::new(token.span.start, token.span.start + first_char.len_utf8()),
            message.to_owned(),
            Some(replacement),
        ));
    }

    Ok(out)
}


// A line boundary is useful for conservative syntax analysis, but it
// does not prove a new sentence after a visible comma, inside a compound
// subordinator, or after an unfinished dependent clause. Keep the
// segmentation contract intact and abstain only from capitalization.
fn sentence_initial_line_continuation_is_plausible(
    ctx: &DetectorContext<'_>,
    previous_start: usize,
    current_start: usize,
) -> bool {
    let prefix = &ctx.text[previous_start..current_start];
    if prefix.bytes().filter(|&byte| byte == b'\n').count() != 1
        || prefix.trim_end().contains(['\r', '\n'])
        || is_markdown_fragment_line_at(ctx.text, previous_start)
    {
        return false;
    }

    let tokens = ctx.tokens();
    let start = tokens.partition_point(|token| token.span.start < previous_start);
    let end = tokens.partition_point(|token| token.span.start < current_start);
    let preceding_line = &tokens[start..end];
    if prefix.trim_end().ends_with(',') {
        // An explicit, visible comma at a single line break is evidence
        // of continuation. Do not infer it from opaque code or a heading.
        return preceding_line.iter().rev()
            .find(|token| token.kind != TokenKind::Whitespace)
            .is_some_and(|token| token.kind == TokenKind::Punctuation
                && token.text == ","
                && !ctx.analysis.span_overlaps_grammar_opaque(token.span))
            && preceding_line.iter().any(|token| token.kind == TokenKind::Word
                && token.text.chars().any(is_cyrillic)
                && !ctx.analysis.span_overlaps_grammar_opaque(token.span));
    }

    let mut words = Vec::new();
    for token in preceding_line {
        match token.kind {
            TokenKind::Whitespace => {}
            TokenKind::Word if !ctx.analysis.span_overlaps_grammar_opaque(token.span) => {
                words.push(token);
            }
            // Explicit punctuation or opaque markup is not this construction.
            _ => return false,
        }
    }
    let normalized = words.iter().map(|word| lower_ru(word.text)).collect::<Vec<_>>();
    let names = normalized.iter().map(String::as_str).collect::<Vec<_>>();
    let next = tokens.get(end).map(|token| lower_ru(token.text));
    if matches!((names.as_slice(), next.as_deref()),
        (["в", "случае"], Some("если")) | (["после", "того"], Some("как")))
    {
        return true;
    }
    let body = match names.as_slice() {
        ["после", "того", "как", ..] | ["в", "случае", "если", ..] => &words[3..],
        _ => return false,
    };
    // Restrict the exception to a single, locally proven predicate at
    // the end of a dependent clause, not an arbitrary unpunctuated line.
    body.len() >= 2
        && body.last().is_some_and(|word| token_is_proven_nonimperative_predicate(ctx, word))
        && body.iter().filter(|word| token_is_proven_nonimperative_predicate(ctx, word)).count() == 1
}

fn particle_hyphen_missing_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    bases: &[String],
    particles: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let tokens = ctx.tokens();
    let base_set: HashSet<String> = bases.iter().map(|s| lower_ru(s)).collect();
    let particle_set: HashSet<String> = particles.iter().map(|s| lower_ru(s)).collect();
    let mut out = Vec::new();

    for i in 0..tokens.len().saturating_sub(2) {
        let base = &tokens[i];
        let ws = &tokens[i + 1];
        let particle = &tokens[i + 2];
        if base.kind == TokenKind::Word
            && ws.kind == TokenKind::Whitespace
            && !ws.text.contains('\n')
            && particle.kind == TokenKind::Word
            && base_set.contains(&lower_ru(base.text))
            && particle_set.contains(&lower_ru(particle.text))
        {
            out.push(mk_issue(
                rule,
                ctx,
                Span::new(base.span.start, particle.span.end),
                message.to_owned(),
                Some(format!("{}-{}", base.text, particle.text)),
            ));
        }
    }

    Ok(out)
}

fn separate_particle_hyphenated_detector(rule: &Rule, ctx: &DetectorContext<'_>, message: &str) -> Result<Vec<Issue>> {
    Ok(HYPHENATED_PARTICLE_RE
        .captures_iter(ctx.text)
        .filter_map(|caps| {
            let whole = caps.get(0)?;
            let stem = caps.get(1)?.as_str();
            let particle = caps.get(2)?.as_str();
            Some(mk_issue(
                rule,
                ctx,
                Span::new(whole.start(), whole.end()),
                message.to_owned(),
                Some(format!("{} {}", stem, particle)),
            ))
        })
        .collect())
}
