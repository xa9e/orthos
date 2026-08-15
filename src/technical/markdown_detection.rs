fn markdown_front_matter_spans(text: &str) -> Vec<TechnicalSpan> {
    let text_start = text.strip_prefix('\u{feff}').map_or(0, |_| '\u{feff}'.len_utf8());
    let body = &text[text_start..];
    let first_end = body.find('\n').unwrap_or(body.len());
    let first_line = body[..first_end].trim_end_matches('\r');
    let delimiter = match first_line {
        "---" => "---",
        "+++" => "+++",
        _ => return Vec::new(),
    };
    if first_end == body.len() {
        return Vec::new();
    }

    let mut offset = text_start + first_end + 1;
    for line_with_newline in text[offset..].split_inclusive('\n') {
        let line = line_with_newline.strip_suffix('\n').unwrap_or(line_with_newline);
        let line = line.strip_suffix('\r').unwrap_or(line);
        let closes = line.trim() == delimiter || (delimiter == "---" && line.trim() == "...");
        if closes {
            return vec![TechnicalSpan {
                span: Span::new(text_start, offset + line_with_newline.len()),
                kind: TechnicalSpanKind::FrontMatter,
            }];
        }
        offset += line_with_newline.len();
    }
    Vec::new()
}

fn markdown_html_comment_spans(text: &str) -> Vec<TechnicalSpan> {
    let mut out = Vec::new();
    let mut search_from = 0usize;
    while let Some(local_start) = text[search_from..].find("<!--") {
        let start = search_from + local_start;
        let content_start = start + "<!--".len();
        let end = text[content_start..]
            .find("-->")
            .map_or(text.len(), |local_end| content_start + local_end + "-->".len());
        out.push(TechnicalSpan {
            span: Span::new(start, end),
            kind: TechnicalSpanKind::HtmlComment,
        });
        if end >= text.len() {
            break;
        }
        search_from = end;
    }
    out
}

fn markdown_fenced_code_spans(text: &str) -> Vec<TechnicalSpan> {
    let mut out = Vec::new();
    let mut open: Option<(usize, char, usize)> = None;
    let mut offset = 0usize;

    for line_with_newline in text.split_inclusive('\n') {
        let line = line_with_newline.strip_suffix('\n').unwrap_or(line_with_newline);
        let line = line.strip_suffix('\r').unwrap_or(line);
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();

        if let Some((start, marker, width)) = open {
            let closing_width = trimmed.chars().take_while(|ch| *ch == marker).count();
            let closes = indent <= 3
                && closing_width >= width
                && trimmed[closing_width..].trim().is_empty();
            if closes {
                out.push(TechnicalSpan {
                    span: Span::new(start, offset + line_with_newline.len()),
                    kind: TechnicalSpanKind::FencedCode,
                });
                open = None;
            }
        } else if indent <= 3 {
            let marker = trimmed.chars().next();
            if matches!(marker, Some('`' | '~')) {
                let marker = marker.unwrap();
                let width = trimmed.chars().take_while(|ch| *ch == marker).count();
                if width >= 3 {
                    open = Some((offset, marker, width));
                }
            }
        }
        offset += line_with_newline.len();
    }

    if let Some((start, _, _)) = open {
        out.push(TechnicalSpan {
            span: Span::new(start, text.len()),
            kind: TechnicalSpanKind::FencedCode,
        });
    }
    out
}

fn markdown_indented_code_spans(text: &str) -> Vec<TechnicalSpan> {
    let mut out = Vec::new();
    let mut offset = 0usize;
    for line_with_newline in text.split_inclusive('\n') {
        let line = line_with_newline.strip_suffix('\n').unwrap_or(line_with_newline);
        let line = line.strip_suffix('\r').unwrap_or(line);
        let leading_spaces = line.bytes().take_while(|byte| *byte == b' ').count();
        let tab_indented = line.starts_with('\t');
        let content_start = if tab_indented { 1 } else { leading_spaces };
        let content = line.get(content_start..).unwrap_or_default();
        if !content.is_empty() && (tab_indented || leading_spaces >= 4) {
            out.push(TechnicalSpan {
                span: Span::new(offset, offset + line.len()),
                kind: TechnicalSpanKind::IndentedCode,
            });
        }
        offset += line_with_newline.len();
    }
    out
}

fn markdown_task_checkbox_spans(text: &str) -> Vec<TechnicalSpan> {
    let mut out = Vec::new();
    let mut offset = 0usize;
    for line_with_newline in text.split_inclusive('\n') {
        let line = line_with_newline.strip_suffix('\n').unwrap_or(line_with_newline);
        let trimmed = line.trim_start();
        let leading = line.len() - trimmed.len();
        let marker_len = if trimmed.starts_with("- [ ] ")
            || trimmed.starts_with("- [x] ")
            || trimmed.starts_with("- [X] ")
            || trimmed.starts_with("* [ ] ")
            || trimmed.starts_with("* [x] ")
            || trimmed.starts_with("* [X] ")
            || trimmed.starts_with("+ [ ] ")
            || trimmed.starts_with("+ [x] ")
            || trimmed.starts_with("+ [X] ")
        {
            Some(2usize)
        } else {
            None
        };
        if let Some(marker_len) = marker_len {
            let checkbox_start = offset + leading + marker_len;
            out.push(TechnicalSpan {
                span: Span::new(checkbox_start, checkbox_start + 3),
                kind: TechnicalSpanKind::MarkdownSyntax,
            });
        }
        offset += line_with_newline.len();
    }
    out
}

fn markdown_destination_spans(text: &str) -> Vec<TechnicalSpan> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut cursor = 0usize;

    while cursor < bytes.len() {
        if bytes[cursor] == b']' && bytes.get(cursor + 1) == Some(&b'(') {
            let mut start = cursor + 2;
            while bytes.get(start).is_some_and(u8::is_ascii_whitespace) {
                start += 1;
            }
            if start >= bytes.len() {
                break;
            }
            let (content_start, end) = if bytes[start] == b'<' {
                let content_start = start + 1;
                let Some(local_end) = text[content_start..].find('>') else {
                    cursor += 2;
                    continue;
                };
                (content_start, content_start + local_end)
            } else {
                let mut end = start;
                let mut nested = 0usize;
                while end < bytes.len() {
                    match bytes[end] {
                        b'\\' if end + 1 < bytes.len() => end += 2,
                        b'(' => {
                            nested += 1;
                            end += 1;
                        }
                        b')' if nested > 0 => {
                            nested -= 1;
                            end += 1;
                        }
                        b')' | b' ' | b'\t' | b'\r' | b'\n' => break,
                        _ => end += 1,
                    }
                }
                (start, end)
            };
            if content_start < end && markdown_destination_like(&text[content_start..end]) {
                out.push(TechnicalSpan {
                    span: Span::new(content_start, end),
                    kind: TechnicalSpanKind::MarkdownDestination,
                });
            }
            cursor = end.max(cursor + 2);
            continue;
        }

        if bytes[cursor] == b'<' {
            if let Some(local_end) = text[cursor + 1..].find('>') {
                let start = cursor + 1;
                let end = start + local_end;
                let candidate = &text[start..end];
                if markdown_destination_like(candidate) {
                    out.push(TechnicalSpan {
                        span: Span::new(start, end),
                        kind: TechnicalSpanKind::MarkdownDestination,
                    });
                }
                cursor = end + 1;
                continue;
            }
        }
        cursor += 1;
    }
    out
}

fn markdown_destination_like(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() || !value.is_ascii() {
        return false;
    }
    let lower = value.to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:")
        || lower.starts_with("ftp://")
        || value.starts_with('#')
        || value.starts_with('/')
        || value.starts_with("./")
        || value.starts_with("../")
        || value.contains('/')
        || value.contains('@')
        || looks_like_technical_atom(value)
}
