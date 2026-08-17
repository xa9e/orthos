fn token_range_for_span(
    tokens: &[Token<'_>],
    start: usize,
    end: usize,
) -> Option<crate::analysis::TokenRange> {
    let start_token = tokens
        .iter()
        .position(|token| token.span.end > start && token.span.start < end)?;
    let end_token = tokens
        .iter()
        .enumerate()
        .rev()
        .find(|(_, token)| token.span.end > start && token.span.start < end)
        .map(|(idx, _)| idx)?;
    crate::analysis::TokenRange::from_usize(start_token, end_token)
}

fn delimiter_spans(text: &str, pairs: &[DelimiterPair]) -> Vec<(Span, Span, DelimiterPair)> {
    let mut stack: Vec<(DelimiterPair, usize)> = Vec::new();
    let mut spans = Vec::new();

    for (idx, ch) in text.char_indices() {
        if pairs.iter().any(|pair| pair.close == ch) {
            if stack.last().is_some_and(|(pair, _)| pair.close == ch) {
                let Some((pair, start)) = stack.pop() else {
                    continue;
                };
                let open_end = start + pair.open.len_utf8();
                let close_start = idx;
                let close_end = idx + ch.len_utf8();
                if open_end <= close_start {
                    spans.push((Span::new(start, close_end), Span::new(open_end, close_start), pair));
                }
                continue;
            }

            if !pairs.iter().any(|pair| pair.open == ch) {
                continue;
            }
        }

        if let Some(pair) = pairs.iter().find(|pair| pair.open == ch) {
            stack.push((*pair, idx));
        }
    }

    spans.sort_by_key(|(span, _, _)| (span.start, span.end));
    spans
}

fn include_closing_boundary_punctuation(text: &str, byte_index: usize) -> usize {
    let mut end = byte_index;
    for (_, ch) in text[byte_index..].char_indices() {
        if !is_closing_boundary_punctuation(ch) {
            break;
        }
        end += ch.len_utf8();
    }
    end
}

fn sentence_segmentation_safe_zones(text: &str) -> Vec<PunctuationSafeZone> {
    punctuation_safe_zone_records(text)
}

fn sentence_terminal_cluster_end(text: &str, byte_index: usize) -> usize {
    let mut end = byte_index;
    for (local, ch) in text[byte_index..].char_indices() {
        if !matches!(ch, '.' | '!' | '?' | '…' | '\n') {
            break;
        }
        end = byte_index + local + ch.len_utf8();
    }
    end
}

fn is_sentence_split_candidate(
    text: &str,
    sentence_start: usize,
    terminal_start: usize,
    terminal_end: usize,
    safe_zones: &[PunctuationSafeZone],
    technical_zones: &[crate::technical::TechnicalSpan],
    markdown_document: bool,
) -> bool {
    let Some((_, ch)) = char_at(text, terminal_start) else {
        return false;
    };

    if technical_zones.iter().any(|zone| {
        zone.span.start <= terminal_start && terminal_start < zone.span.end
    }) {
        return false;
    }

    if markdown_document
        && ch == '\n'
        && markdown_single_newline_is_soft_wrap(text, terminal_start, terminal_end)
    {
        return false;
    }
    if markdown_document && markdown_code_span_contains(text, terminal_start) {
        return false;
    }

    if ch == '.' && terminal_end == terminal_start + ch.len_utf8() && is_probable_abbreviation_period(text, sentence_start, terminal_start) {
        return false;
    }

    let boundary_end = include_closing_boundary_punctuation(text, terminal_end);
    if let Some(zone) = safe_zones
        .iter()
        .find(|zone| zone.span.start < terminal_start && terminal_start < zone.span.end)
    {
        if boundary_end < zone.span.end {
            return false;
        }

        if matches!(zone.kind, PunctuationSafeZoneKind::Parenthetical) && !looks_like_sentence_continues_after(text, zone.span.end) {
            return true;
        }

        return !looks_like_sentence_continues_after(text, boundary_end);
    }

    true
}

fn looks_like_sentence_continues_after(text: &str, byte_index: usize) -> bool {
    let Some((_, ch)) = next_non_ws_char_from(text, byte_index) else {
        return false;
    };
    matches!(ch, '—' | '-' | ',' | ';' | ':') || ch.is_lowercase()
}

fn is_probable_abbreviation_period(text: &str, sentence_start: usize, period_idx: usize) -> bool {
    if is_decimal_separator_period(text, period_idx) {
        return true;
    }

    let prefix = lower_ru(text[sentence_start..=period_idx].trim_end());
    if ["т.е.", "т. е.", "т.к.", "т. к.", "т.п.", "т. п.", "т.д.", "т. д."].iter().any(|abbr| prefix.ends_with(*abbr)) {
        return true;
    }

    let Some(word_start) = word_start_before(text, period_idx) else {
        return false;
    };
    let word = &text[word_start..period_idx];
    let normalized = lower_ru(word);

    if is_known_abbreviation_word(&normalized) {
        return true;
    }

    if word.chars().count() == 1 && word.chars().all(|ch| ch.is_uppercase()) {
        return next_non_ws_char_from(text, period_idx + 1).is_some_and(|(_, next)| next.is_uppercase());
    }

    false
}

fn is_decimal_separator_period(text: &str, period_idx: usize) -> bool {
    previous_char(text, period_idx).is_some_and(|(_, ch)| ch.is_ascii_digit())
        && next_char(text, period_idx + 1).is_some_and(|(_, ch)| ch.is_ascii_digit())
}

fn is_known_abbreviation_word(word: &str) -> bool {
    matches!(
        word,
        "г" | "ул"
            | "д"
            | "кв"
            | "стр"
            | "рис"
            | "см"
            | "им"
            | "тов"
            | "проф"
            | "доц"
            | "акад"
            | "др"
            | "пр"
            | "т"
            | "н"
            | "э"
            | "руб"
            | "коп"
            | "тыс"
            | "млн"
            | "млрд"
            | "зам"
            | "нач"
            | "ред"
    )
}

fn looks_like_markdown_document(text: &str) -> bool {
    text.lines().any(|line| {
        let trimmed = line.trim_start();
        let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
        ((1..=6).contains(&hashes)
            && trimmed[hashes..]
                .chars()
                .next()
                .is_none_or(char::is_whitespace))
            || trimmed.starts_with("```")
            || trimmed.starts_with("~~~")
            || (trimmed.contains('[') && trimmed.contains("]("))
            || matches!(
                trimmed.get(..6),
                Some("- [ ] ") | Some("- [x] ") | Some("- [X] ")
            )
    })
}

fn markdown_single_newline_is_soft_wrap(text: &str, start: usize, end: usize) -> bool {
    if text[start..end].chars().filter(|ch| *ch == '\n').count() != 1 {
        return false;
    }
    let previous_line_start = text[..start].rfind('\n').map_or(0, |idx| idx + 1);
    let previous_line = text[previous_line_start..start]
        .trim_end_matches(['\r', ' ', '\t']);
    if previous_line.is_empty() {
        return false;
    }
    let Some((_, next)) = next_non_ws_char_from(text, end) else {
        return false;
    };
    next.is_lowercase()
        || markdown_inline_link_label_initial(text, end).is_some_and(char::is_lowercase)
}

fn markdown_inline_link_label_initial(text: &str, offset: usize) -> Option<char> {
    if offset > text.len() || !text.is_char_boundary(offset) {
        return None;
    }
    let line_end = text[offset..]
        .find('\n')
        .map_or(text.len(), |local| offset + local);
    let line = text[offset..line_end].trim_start_matches([' ', '\t', '\r']);
    let label = line.strip_prefix('[')?;
    let close = label.find("](")?;
    label[..close].chars().find(|ch| ch.is_alphabetic())
}

fn markdown_code_span_contains(text: &str, byte_index: usize) -> bool {
    let bytes = text.as_bytes();
    let mut cursor = 0usize;
    let mut open_run: Option<usize> = None;
    while cursor < bytes.len() && cursor <= byte_index {
        if bytes[cursor] != b'`' {
            cursor += 1;
            continue;
        }
        let start = cursor;
        while cursor < bytes.len() && bytes[cursor] == b'`' {
            cursor += 1;
        }
        let run = cursor - start;
        match open_run {
            None => open_run = Some(run),
            Some(expected) if expected == run => open_run = None,
            Some(_) => {}
        }
    }
    open_run.is_some()
}
