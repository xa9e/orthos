fn kind_rank(kind: TechnicalSpanKind) -> u8 {
    match kind {
        TechnicalSpanKind::InlineCode => 0,
        TechnicalSpanKind::FrontMatter => 1,
        TechnicalSpanKind::HtmlComment => 2,
        TechnicalSpanKind::FencedCode => 3,
        TechnicalSpanKind::IndentedCode => 4,
        TechnicalSpanKind::MarkdownSyntax => 5,
        TechnicalSpanKind::MarkdownDestination => 6,
        TechnicalSpanKind::Url => 7,
        TechnicalSpanKind::EmailOrCoordinate => 8,
        TechnicalSpanKind::PathOrIdentifier => 9,
        TechnicalSpanKind::TechnicalAtom => 10,
        TechnicalSpanKind::MorphologicalCompound => 11,
        TechnicalSpanKind::ForeignPhrase => 12,
    }
}

fn is_compound_separator(ch: char) -> bool {
    matches!(ch, '-' | '‑' | '–' | '\'' | '’')
}

fn inline_code_spans(text: &str) -> Vec<TechnicalSpan> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut cursor = 0usize;
    while cursor < bytes.len() {
        let Some(local) = bytes[cursor..].iter().position(|byte| *byte == b'`') else {
            break;
        };
        let start = cursor + local;
        let mut run = 1usize;
        while start + run < bytes.len() && bytes[start + run] == b'`' {
            run += 1;
        }
        let search_from = start + run;
        let needle = "`".repeat(run);
        let Some(close_local) = text[search_from..].find(&needle) else {
            break;
        };
        let end = search_from + close_local + run;
        out.push(TechnicalSpan {
            span: Span::new(start, end),
            kind: TechnicalSpanKind::InlineCode,
        });
        cursor = end;
    }
    out
}

fn technical_atom_spans(text: &str) -> Vec<TechnicalSpan> {
    let mut out = Vec::new();
    let mut start = None;
    for (idx, ch) in text.char_indices().chain(std::iter::once((text.len(), ' '))) {
        if !ch.is_whitespace() && idx < text.len() {
            start.get_or_insert(idx);
            continue;
        }
        let Some(atom_start) = start.take() else { continue; };
        let (trimmed_start, trimmed_end) = trim_atom(text, atom_start, idx);
        if trimmed_start >= trimmed_end {
            continue;
        }
        let atom = &text[trimmed_start..trimmed_end];
        let Some(kind) = classify_atom(atom) else { continue; };
        out.push(TechnicalSpan {
            span: Span::new(trimmed_start, trimmed_end),
            kind,
        });
    }
    out
}

fn trim_atom(text: &str, mut start: usize, mut end: usize) -> (usize, usize) {
    while start < end {
        let ch = text[start..end].chars().next().unwrap();
        if !matches!(ch, '(' | '[' | '{' | '«' | '“' | '„' | '"') {
            break;
        }
        start += ch.len_utf8();
    }
    while start < end {
        let ch = text[start..end].chars().next_back().unwrap();
        if !matches!(ch, ',' | ';' | '!' | '?' | '.' | ')' | ']' | '}' | '»' | '”' | '"') {
            break;
        }
        end -= ch.len_utf8();
    }
    (start, end)
}

fn classify_atom(atom: &str) -> Option<TechnicalSpanKind> {
    if is_intentional_mixed_script_compound(atom) {
        return Some(TechnicalSpanKind::MorphologicalCompound);
    }
    if looks_like_bare_domain(atom) {
        return Some(TechnicalSpanKind::Url);
    }
    let lower = atom.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("ftp://") || lower.starts_with("www.") {
        return Some(TechnicalSpanKind::Url);
    }
    if atom.contains('@') && atom.is_ascii() {
        return Some(TechnicalSpanKind::EmailOrCoordinate);
    }
    if looks_like_path_or_identifier(atom) {
        return Some(TechnicalSpanKind::PathOrIdentifier);
    }
    if looks_like_technical_atom(atom) {
        return Some(TechnicalSpanKind::TechnicalAtom);
    }
    None
}

fn looks_like_bare_domain(atom: &str) -> bool {
    let candidate = atom.trim_end_matches(':');
    let Some((host, tld)) = candidate.rsplit_once('.') else {
        return false;
    };
    if host.len() < 2
        || host.chars().any(char::is_whitespace)
        || !host
            .chars()
            .all(|ch| ch.is_alphanumeric() || matches!(ch, '-' | '.'))
    {
        return false;
    }
    matches!(
        tld.to_lowercase().as_str(),
        "ru" | "ру" | "рф" | "com" | "org" | "net" | "io" | "dev" | "tech" | "ai"
    )
}

fn looks_like_path_or_identifier(atom: &str) -> bool {
    // CLI flags and underscore identifiers remain technical even when their value/name
    // contains Cyrillic. Keep broader path/operator heuristics ASCII-only.
    if atom.starts_with("--") || atom.contains('_') {
        return true;
    }
    if !atom.is_ascii() {
        return false;
    }
    looks_like_dotfile(atom)
        || atom.starts_with('/')
        || atom.starts_with("./")
        || atom.starts_with("../")
        || atom.starts_with("~/")
        || atom.contains('/')
        || atom.contains('\\')
        || atom.contains("::")
        || atom.contains("->")
        || atom.contains("=>")
        || atom.contains("==")
        || atom.contains("!=")
}

fn looks_like_dotfile(atom: &str) -> bool {
    let Some(body) = atom.strip_prefix('.') else {
        return false;
    };
    !body.is_empty()
        && body.chars().any(|ch| ch.is_ascii_alphabetic())
        && body
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'))
}

fn looks_like_technical_atom(atom: &str) -> bool {
    if is_known_technical_name_atom(atom) {
        return true;
    }
    if looks_like_bare_domain(atom) {
        return true;
    }
    if !atom.is_ascii() {
        return false;
    }
    let has_ascii_letter = atom.chars().any(|ch| ch.is_ascii_alphabetic());
    let has_ascii_digit = atom.chars().any(|ch| ch.is_ascii_digit());
    let compact_identifier = atom
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'));
    if has_ascii_letter
        && compact_identifier
        && (has_ascii_digit || atom.chars().skip(1).any(|ch| ch.is_ascii_uppercase()))
    {
        return true;
    }
    if is_common_technical_abbreviation(atom) || matches!(atom, "C++" | "C#" | ".NET") {
        return true;
    }
    if atom.contains('+') || atom.contains('#') || atom.contains('<') || atom.contains('>') {
        return atom.chars().any(|ch| ch.is_ascii_alphabetic());
    }
    if atom.contains(':') && atom.chars().any(|ch| ch.is_ascii_digit()) {
        return true;
    }
    if !atom.contains('.') {
        return false;
    }

    let dot_count = atom.bytes().filter(|byte| *byte == b'.').count();
    let suffix = atom.rsplit('.').next().unwrap_or_default().trim_matches(|ch: char| !ch.is_ascii_alphanumeric());
    let known_suffix = matches!(
        suffix.to_ascii_lowercase().as_str(),
        "js" | "ts" | "jsx" | "tsx" | "json" | "md" | "rs" | "py" | "go" | "java" | "kt" | "rb" | "php" |
        "toml" | "yaml" | "yml" | "xml" | "html" | "css" | "scss" | "sql" | "csv" | "tsv" | "ini" | "conf" |
        "env" | "sh" | "lock" | "log" | "io" | "com" | "org" | "net" | "dev" | "tech"
    );
    dot_count >= 2
        || known_suffix
        || atom.chars().any(|ch| ch.is_ascii_digit())
        || atom.chars().skip(1).any(|ch| ch.is_ascii_uppercase())
        || atom.contains('(')
}

fn foreign_phrase_spans(text: &str, tokens: &[Token<'_>]) -> Vec<TechnicalSpan> {
    let words = tokens
        .iter()
        .filter(|token| token.kind == TokenKind::Word)
        .collect::<Vec<_>>();
    let mut out = Vec::new();
    let mut run_start = None;
    let mut run_end = 0usize;
    let mut run_words = 0usize;

    for word in words {
        let latin = is_pure_latin_word(word.text) && !is_known_technical_name_atom(word.text);
        let can_extend = run_words > 0
            && latin
            && foreign_separator(&text[run_end..word.span.start]);
        if can_extend {
            run_end = word.span.end;
            run_words += 1;
            continue;
        }
        flush_foreign_run(&mut out, run_start, run_end, run_words);
        if latin {
            run_start = Some(word.span.start);
            run_end = word.span.end;
            run_words = 1;
        } else {
            run_start = None;
            run_end = 0;
            run_words = 0;
        }
    }
    flush_foreign_run(&mut out, run_start, run_end, run_words);
    out
}

fn foreign_separator(value: &str) -> bool {
    !value.contains(['\n', '\r', '.', '!', '?'])
        && value.chars().all(|ch| ch.is_whitespace() || matches!(ch, ',' | ':' | ';' | '-' | '‑' | '–' | '—' | '/' | '&' | '\'' | '"'))
}

fn flush_foreign_run(out: &mut Vec<TechnicalSpan>, start: Option<usize>, end: usize, words: usize) {
    if words >= 2 {
        out.push(TechnicalSpan {
            span: Span::new(start.unwrap_or(end), end),
            kind: TechnicalSpanKind::ForeignPhrase,
        });
    }
}

#[cfg(test)]
mod detection_tests {
    use super::*;

    #[test]
    fn bare_unicode_domain_classifier_accepts_cyrillic_host() {
        assert!(looks_like_bare_domain("Грамота.ру"));
        assert!(looks_like_bare_domain("Грамота.ру:"));
        assert_eq!(classify_atom("Грамота.ру:"), Some(TechnicalSpanKind::Url));
        assert_eq!(
            classify_atom("API-шлюз"),
            Some(TechnicalSpanKind::MorphologicalCompound)
        );
    }

    #[test]
    fn cli_flags_and_underscore_identifiers_can_contain_cyrillic() {
        for atom in ["--state=непроверен", "непроверен_state", "--непринятый"] {
            assert_eq!(
                classify_atom(atom),
                Some(TechnicalSpanKind::PathOrIdentifier),
                "{atom}"
            );
        }
        assert_eq!(classify_atom("непроверен"), None);
    }
}
