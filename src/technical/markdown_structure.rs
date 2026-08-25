pub(crate) fn trim_trailing_markdown_structural_tail(text: &str) -> &str {
    let mut trimmed = text.trim_end();
    loop {
        if trimmed.is_empty() {
            return trimmed;
        }
        if let Some(prefix) = trim_trailing_markdown_fence(trimmed) {
            trimmed = prefix.trim_end();
            continue;
        }
        let line_start = trimmed.rfind('\n').map_or(0, |idx| idx + 1);
        let line = &trimmed[line_start..];
        if markdown_setext_underline(line.trim()) {
            let before_line = &trimmed[..line_start];
            let without_newline = before_line.strip_suffix('\n').unwrap_or(before_line);
            let previous_start = without_newline.rfind('\n').map_or(0, |idx| idx + 1);
            let previous = &without_newline[previous_start..];
            if !previous.trim().is_empty() {
                trimmed = without_newline[..previous_start].trim_end();
                continue;
            }
        }
        if is_markdown_fragment_line_at(trimmed, line_start) {
            trimmed = trimmed[..line_start].trim_end();
            continue;
        }
        return trimmed;
    }
}

fn trim_trailing_markdown_fence(text: &str) -> Option<&str> {
    let closing_start = text.rfind('\n').map_or(0, |idx| idx + 1);
    let closing = text[closing_start..].trim();
    let marker = if closing.len() >= 3 && closing.chars().all(|ch| ch == '`') {
        '`'
    } else if closing.len() >= 3 && closing.chars().all(|ch| ch == '~') {
        '~'
    } else {
        return None;
    };
    let required = closing.chars().count();
    let prefix = &text[..closing_start];
    let mut cursor = prefix.strip_suffix('\n').unwrap_or(prefix).len();
    loop {
        let start = prefix[..cursor].rfind('\n').map_or(0, |idx| idx + 1);
        let line = prefix[start..cursor].trim_start();
        let fence_len = line.chars().take_while(|ch| *ch == marker).count();
        if fence_len >= required {
            return Some(&text[..start]);
        }
        if start == 0 {
            return None;
        }
        cursor = start - 1;
    }
}

fn markdown_setext_underline(value: &str) -> bool {
    value.len() >= 3
        && (value.chars().all(|ch| ch == '=') || value.chars().all(|ch| ch == '-'))
}

pub fn is_markdown_non_sentence_block(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    let first_line = trimmed.lines().next().unwrap_or(trimmed).trim_start();
    let last_line_start = trimmed.rfind('\n').map_or(0, |idx| idx + 1);
    let last_line = &trimmed[last_line_start..];
    if markdown_fragment_line_syntax(last_line.trim_start())
        || markdown_list_continuation_line(trimmed, last_line_start, last_line)
    {
        return true;
    }
    let hashes = first_line.chars().take_while(|ch| *ch == '#').count();
    if (1..=6).contains(&hashes)
        && first_line[hashes..]
            .chars()
            .next()
            .is_none_or(char::is_whitespace)
    {
        return true;
    }
    if (trimmed.starts_with("```") && trimmed.ends_with("```"))
        || (trimmed.starts_with("~~~") && trimmed.ends_with("~~~"))
    {
        return true;
    }
    let mut lines = trimmed
        .lines()
        .rev()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    if let Some(last) = lines.next()
        && last.len() >= 3
        && (last.chars().all(|ch| ch == '=') || last.chars().all(|ch| ch == '-'))
        && lines.next().is_some()
    {
        return true;
    }
    false
}

pub fn is_markdown_fragment_line_at(text: &str, offset: usize) -> bool {
    if offset > text.len() || !text.is_char_boundary(offset) {
        return false;
    }
    let line_start = text[..offset].rfind('\n').map_or(0, |idx| idx + 1);
    let line_end = text[offset..]
        .find('\n')
        .map_or(text.len(), |idx| offset + idx);
    let line = &text[line_start..line_end];
    let trimmed = line.trim_start();
    if trimmed.is_empty() {
        return false;
    }
    markdown_fragment_line_syntax(trimmed)
        || markdown_list_continuation_line(text, line_start, line)
}

fn markdown_fragment_line_syntax(value: &str) -> bool {
    markdown_atx_heading(value)
        || is_standalone_markdown_image_line(value)
        || markdown_reference_definition(value)
        || value.starts_with('>')
        || value.starts_with(": ")
        || value.starts_with("<!--")
        || (value.starts_with('|') && value.matches('|').count() >= 2)
        || markdown_unordered_list_item(value)
        || markdown_ordered_list_item(value)
}

fn markdown_reference_definition(value: &str) -> bool {
    let Some(rest) = value.strip_prefix('[') else {
        return false;
    };
    let Some(close) = rest.find("]:" ) else {
        return false;
    };
    close > 0 && !rest[close + 2..].trim().is_empty()
}

fn markdown_atx_heading(value: &str) -> bool {
    let hashes = value.chars().take_while(|ch| *ch == '#').count();
    (1..=6).contains(&hashes)
        && value[hashes..]
            .chars()
            .next()
            .is_none_or(char::is_whitespace)
}

fn markdown_unordered_list_item(value: &str) -> bool {
    ["- ", "* ", "+ "]
        .iter()
        .any(|marker| value.starts_with(marker))
        || ["- [ ] ", "- [x] ", "- [X] ", "* [ ] ", "* [x] ", "* [X] "]
            .iter()
            .any(|marker| value.starts_with(marker))
}

fn markdown_ordered_list_item(value: &str) -> bool {
    let digit_count = value.chars().take_while(|ch| ch.is_ascii_digit()).count();
    if digit_count == 0 {
        return false;
    }
    let rest = &value[digit_count..];
    rest.strip_prefix('.')
        .or_else(|| rest.strip_prefix(')'))
        .is_some_and(|tail| tail.starts_with(char::is_whitespace))
}

pub fn is_markdown_heading_line_at(text: &str, offset: usize) -> bool {
    if offset > text.len() || !text.is_char_boundary(offset) {
        return false;
    }
    let line_start = text[..offset].rfind('\n').map_or(0, |idx| idx + 1);
    let line_end = text[offset..]
        .find('\n')
        .map_or(text.len(), |idx| offset + idx);
    markdown_atx_heading(text[line_start..line_end].trim_start())
}

pub fn is_markdown_structural_indentation(text: &str, span: Span) -> bool {
    if span.start >= span.end
        || span.end > text.len()
        || !text.is_char_boundary(span.start)
        || !text.is_char_boundary(span.end)
    {
        return false;
    }
    let line_start = text[..span.start].rfind('\n').map_or(0, |idx| idx + 1);
    if span.start != line_start
        || !text[span.start..span.end]
            .chars()
            .all(|ch| matches!(ch, ' ' | '\t'))
    {
        return false;
    }
    let line_end = text[span.end..]
        .find('\n')
        .map_or(text.len(), |idx| span.end + idx);
    let rest = &text[span.end..line_end];
    markdown_unordered_list_item(rest)
        || markdown_ordered_list_item(rest)
        || rest.starts_with('>')
        || (rest.starts_with('|') && rest.matches('|').count() >= 2)
        || markdown_list_continuation_indent(text, line_start)
            .is_some_and(|required| markdown_indent_width(&text[span.start..span.end]) >= required)
}

fn markdown_list_continuation_line(text: &str, line_start: usize, line: &str) -> bool {
    let current_indent = markdown_indent_width(line);
    current_indent > 0
        && markdown_list_continuation_indent(text, line_start)
            .is_some_and(|required| current_indent >= required)
}

fn markdown_list_continuation_indent(text: &str, line_start: usize) -> Option<usize> {
    let mut end = line_start.checked_sub(1)?;
    loop {
        let start = text[..end].rfind('\n').map_or(0, |idx| idx + 1);
        let line = &text[start..end];
        if line.trim().is_empty() {
            return None;
        }
        let leading = markdown_indent_width(line);
        let trimmed = line.trim_start_matches([' ', '\t']);
        if let Some(marker_width) = markdown_list_content_indent(trimmed) {
            return Some(leading + marker_width);
        }
        if leading == 0 || start == 0 {
            return None;
        }
        end = start - 1;
    }
}

fn markdown_list_content_indent(value: &str) -> Option<usize> {
    if ["- ", "* ", "+ "]
        .iter()
        .any(|marker| value.starts_with(marker))
    {
        return Some(2);
    }
    let digits = value.chars().take_while(|ch| ch.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let rest = &value[digits..];
    rest.strip_prefix('.')
        .or_else(|| rest.strip_prefix(')'))
        .filter(|tail| tail.starts_with(char::is_whitespace))
        .map(|_| digits + 2)
}

fn markdown_indent_width(value: &str) -> usize {
    value
        .chars()
        .take_while(|ch| matches!(ch, ' ' | '\t'))
        .map(|ch| if ch == '\t' { 4 } else { 1 })
        .sum()
}
