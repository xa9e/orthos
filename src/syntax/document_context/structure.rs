fn heading_candidates(
    text: &str,
    fenced_code_spans: &[Span],
) -> Vec<HeadingCandidate> {
    let markdown_mode = line_records(text).into_iter().any(|line| {
        let raw = &text[line.start..line.end];
        markdown_atx_heading_line(raw.trim_start())
    });
    line_records(text)
        .into_iter()
        .filter(|line| !line_is_inside_any_span(*line, fenced_code_spans))
        .filter_map(|line| heading_candidate_for_line(text, line, !markdown_mode))
        .collect()
}

fn heading_candidate_for_line(
    text: &str,
    line: LineRecord,
    allow_plain_short_line: bool,
) -> Option<HeadingCandidate> {
    let raw = &text[line.start..line.end];
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let leading_ws = raw.len() - raw.trim_start().len();
    let start = line.start + leading_ws;
    if trimmed.starts_with('#') {
        let title = trimmed.trim_start_matches('#').trim().to_owned();
        return Some(HeadingCandidate {
            line_number: line.number,
            span: Span::new(start, line.end),
            text: title.clone(),
            style: HeadingStyle::MarkdownAtx,
            has_terminal_punctuation: has_heading_style_terminal_punctuation(&title),
        });
    }
    if allow_plain_short_line
        && trimmed.chars().count() <= 80
        && !has_terminal_punctuation(trimmed)
        && !looks_like_list_item(trimmed)
    {
        return Some(HeadingCandidate {
            line_number: line.number,
            span: Span::new(start, line.end),
            text: trimmed.to_owned(),
            style: HeadingStyle::PlainShortLine,
            has_terminal_punctuation: false,
        });
    }
    None
}

fn list_item_candidates(text: &str, fenced_code_spans: &[Span]) -> Vec<ListItemCandidate> {
    line_records(text)
        .into_iter()
        .filter(|line| !line_is_inside_any_span(*line, fenced_code_spans))
        .filter_map(|line| list_item_candidate_for_line(text, line))
        .collect()
}

fn markdown_atx_heading_line(value: &str) -> bool {
    let hashes = value.chars().take_while(|ch| *ch == '#').count();
    (1..=6).contains(&hashes)
        && value[hashes..]
            .chars()
            .next()
            .is_none_or(char::is_whitespace)
}

fn line_is_inside_any_span(line: LineRecord, spans: &[Span]) -> bool {
    spans
        .iter()
        .any(|span| span.start <= line.start && line.end <= span.end)
}

fn list_item_candidate_for_line(text: &str, line: LineRecord) -> Option<ListItemCandidate> {
    let raw = &text[line.start..line.end];
    let trimmed = raw.trim_start();
    let leading_ws = raw.len() - trimmed.len();
    let (marker, marker_kind, body) = parse_list_marker(trimmed)?;
    Some(ListItemCandidate {
        line_number: line.number,
        span: Span::new(line.start + leading_ws, line.end),
        marker: marker.to_owned(),
        marker_kind,
        body: body.trim().to_owned(),
        has_terminal_punctuation: has_terminal_punctuation(body.trim()),
    })
}

fn parse_list_marker(value: &str) -> Option<(&str, ListMarkerKind, &str)> {
    for (marker, kind) in [("- ", ListMarkerKind::Dash), ("* ", ListMarkerKind::Asterisk), ("• ", ListMarkerKind::Bullet)] {
        if let Some(body) = value.strip_prefix(marker) {
            return Some((marker.trim(), kind, body));
        }
    }
    let (marker, body) = value.split_once(' ')?;
    let number = marker.strip_suffix('.')?;
    (!number.is_empty() && number.chars().all(|ch| ch.is_ascii_digit()))
        .then_some((marker, ListMarkerKind::Numbered, body))
}

fn document_style_profile(
    text: &str,
    headings: &[HeadingCandidate],
    list_items: &[ListItemCandidate],
) -> DocumentStyleProfile {
    let mut heading_punctuation = headings.iter().map(|heading| heading.has_terminal_punctuation).collect::<Vec<_>>();
    heading_punctuation.sort_unstable();
    heading_punctuation.dedup();
    let mut unordered_list_markers = list_items
        .iter()
        .filter_map(|item| match item.marker_kind {
            ListMarkerKind::Numbered => None,
            marker => Some(marker),
        })
        .collect::<Vec<_>>();
    unordered_list_markers.sort_unstable();
    unordered_list_markers.dedup();
    DocumentStyleProfile {
        paragraph_count: text.split("\n\n").filter(|part| !part.trim().is_empty()).count(),
        heading_count: headings.len(),
        list_item_count: list_items.len(),
        mixed_heading_punctuation: heading_punctuation.len() > 1,
        // Ordered and unordered lists commonly coexist in Markdown. The style
        // warning is only useful when unordered marker styles themselves vary.
        mixed_list_markers: unordered_list_markers.len() > 1,
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct LineRecord {
    number: usize,
    start: usize,
    end: usize,
}

fn line_records(text: &str) -> Vec<LineRecord> {
    let mut records = Vec::new();
    let mut start = 0;
    let mut number = 1;
    for (idx, ch) in text.char_indices() {
        if ch == '\n' {
            records.push(LineRecord { number, start, end: idx });
            start = idx + ch.len_utf8();
            number += 1;
        }
    }
    records.push(LineRecord { number, start, end: text.len() });
    records
}

fn looks_like_list_item(value: &str) -> bool {
    parse_list_marker(value).is_some()
}

fn has_heading_style_terminal_punctuation(value: &str) -> bool {
    value
        .chars()
        .next_back()
        .is_some_and(|ch| matches!(ch, '.' | ':' | ';'))
}

fn has_terminal_punctuation(value: &str) -> bool {
    value.chars().next_back().is_some_and(|ch| matches!(ch, '.' | '!' | '?' | ':' | ';'))
}
