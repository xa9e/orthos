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

/// Protect quoted config entries pasted inline, not every quotation. A bare
/// Russian speech introducer (`он написал: "…"`) is deliberately not a key.
/// The value must close on the same line. Escaped quotes stay inside it.
fn quoted_assignment_spans(text: &str) -> Vec<TechnicalSpan> {
    if !text.contains(['=', ':']) || !text.contains(['"', '\'']) {
        return Vec::new();
    }
    static PAIR: Lazy<regex::Regex> = Lazy::new(|| {
        regex::Regex::new(concat!(
            r#"(?m)(?:^|[\t ,;{])("#,
            r#"(?:[a-zA-Z_а-яА-ЯЁё][a-zA-Z_а-яА-ЯЁё0-9.-]*[\t ]*="#,
            r#"|[a-zA-Z_][a-zA-Z_0-9.-]*[\t ]*:"#,
            r#"|(?:"[^"\r\n]+"|'[^'\r\n]+')[\t ]*[:=])"#,
            r#"[\t ]*(?:"(?:[^"\\\r\n]|\\[^\r\n])*"|'(?:[^'\\\r\n]|\\[^\r\n])*'))"#,
        )).expect("valid quoted assignment regex")
    });
    PAIR.captures_iter(text)
        .filter_map(|captures| captures.get(1))
        .map(|entry| TechnicalSpan {
            span: Span::new(entry.start(), entry.end()),
            kind: TechnicalSpanKind::InlineCode,
        })
        .collect()
}

// A bare question-mark operator followed by an actual prose separator
// is notation, not a sentence terminal. Protect only the operator byte;
// the descriptive noun and the following prose separator remain checkable.
fn explicit_question_operator_mentions(tokens: &[Token<'_>]) -> Vec<TechnicalSpan> {
    tokens.windows(3).filter_map(|window| {
        let [noun, gap, punctuation] = window else { return None; };
        if noun.kind != TokenKind::Word
            || !matches!(lower_ru(noun.text).as_str(),
                "оператор" | "оператора" | "оператору" | "оператором" | "операторе")
            || gap.kind != TokenKind::Whitespace
            || gap.text.contains(['\n', '\r'])
            || punctuation.kind != TokenKind::Punctuation
            || !matches!(punctuation.text, "?," | "?;" | "?:")
        {
            return None;
        }
        Some(TechnicalSpan {
            span: Span::new(punctuation.span.start, punctuation.span.start + 1),
            kind: TechnicalSpanKind::TechnicalAtom,
        })
    }).collect()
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
        if let Some(prefix_end) = reviewed_dotted_prefix_before_russian_prose(atom) {
            out.push(TechnicalSpan {
                span: Span::new(trimmed_start, trimmed_start + prefix_end),
                kind: TechnicalSpanKind::TechnicalAtom,
            });
            continue;
        }
        let kind = if looks_like_contextual_merge_request_reference(text, trimmed_start, atom) {
            TechnicalSpanKind::TechnicalAtom
        } else {
            let Some(kind) = classify_atom(atom) else { continue; };
            kind
        };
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
    if looks_like_maven_coordinate(atom) {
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

/// A qualified Java-style group and a nonempty ASCII artifact are strong
/// evidence of a Maven coordinate. Do not classify arbitrary "word:word"
/// prose as technical notation. Optional colon-separated fields cover
/// versions, packaging, and classifiers without swallowing punctuation.
fn looks_like_maven_coordinate(atom: &str) -> bool {
    let mut fields = atom.split(':');
    let Some(group) = fields.next() else { return false; };
    let Some(artifact) = fields.next() else { return false; };
    let valid_component = |part: &str| {
        !part.is_empty()
            && part.as_bytes()[0].is_ascii_alphanumeric()
            && part.as_bytes()[part.len() - 1].is_ascii_alphanumeric()
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    };
    if !group.contains('.')
        || !group.split('.').all(valid_component)
        || !group.bytes().any(|b| b.is_ascii_alphabetic())
        || !artifact.bytes().any(|b| b.is_ascii_alphabetic())
    {
        return false;
    }
    let valid_field = |field: &str| field.split('.').all(valid_component);
    valid_field(artifact)
        && fields.enumerate().all(|(index, field)| index < 3 && valid_field(field))
}

/// GitLab's unqualified !number is ambiguous outside a reference context
/// ("Стоп!57 ..." can be a punctuation error). Require a local MR label;
/// no whitespace, punctuation, or paragraph after the bang is swallowed.
fn looks_like_contextual_merge_request_reference(text: &str, start: usize, atom: &str) -> bool {
    let Some(number) = atom.strip_prefix('!') else { return false; };
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit())
        || number.starts_with('0')
    {
        return false;
    }
    let prefix = &text[..start];
    if !prefix.ends_with([' ', '\t']) {
        return false;
    }
    let line = prefix.rsplit(['\r', '\n']).next().unwrap_or_default();
    let mut words = line.trim_end_matches([' ', '\t'])
        .rsplit([' ', '\t']).filter(|word| !word.is_empty());
    let Some(last) = words.next() else { return false; };
    last.eq_ignore_ascii_case("MR")
        || (last.eq_ignore_ascii_case("request")
            && words.next().is_some_and(|word| word.eq_ignore_ascii_case("merge")))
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

/// Recognize reviewed dotted references without accepting arbitrary
/// word.word sequences as technical syntax. Match the entire trimmed atom:
/// sentence punctuation remains outside its protected span.
fn looks_like_reviewed_dotted_reference(atom: &str) -> bool {
    let Some((stem, suffix)) = atom.rsplit_once('.') else {
        return false;
    };
    // Case-sensitive JavaScript static methods (MDN Promise reference).
    if stem == "Promise"
        && matches!(suffix, "all" | "allSettled" | "any" | "race" | "reject" | "resolve" | "try" | "withResolvers")
    {
        return true;
    }
    // Reviewed archive extension and systemd.unit(5) type suffixes.
    // This is an ASCII filename subset, not a general unit-name validator.
    matches!(
        suffix,
        "tar" | "service" | "socket" | "device" | "mount" | "automount"
            | "swap" | "target" | "path" | "timer" | "slice" | "scope"
    )
        && stem.bytes().any(|b| b.is_ascii_alphabetic())
        && stem.split('.').all(|part| {
            !part.is_empty()
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
}

/// A missing space can join a reviewed reference to Russian prose.
/// Protect only the reference; the delimiter is still punctuation.
fn reviewed_dotted_prefix_before_russian_prose(atom: &str) -> Option<usize> {
    let (boundary, first) = atom.char_indices().find(|(_, ch)| !ch.is_ascii())?;
    if !has_cyrillic(&atom[boundary..boundary + first.len_utf8()]) {
        return None;
    }
    let prefix_end = boundary.checked_sub(1)?;
    if !matches!(atom.as_bytes()[prefix_end], b',' | b';' | b':' | b'.' | b'!' | b'?') {
        return None;
    }
    looks_like_reviewed_dotted_reference(&atom[..prefix_end]).then_some(prefix_end)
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

    if looks_like_reviewed_dotted_reference(atom) {
        return true;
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
    fn explicit_question_operator_protects_only_symbol() {
        for text in ["оператором ?, если", "оператор ?, когда", "оператору ?; далее"] {
            let start = text.find('?').unwrap();
            assert_eq!(explicit_question_operator_mentions(&crate::text::tokenize(text)),
                vec![TechnicalSpan { span: Span::new(start, start + 1), kind: TechnicalSpanKind::TechnicalAtom }], "{text}");
        }
        for text in ["Это оператор ?", "оператор? Затем", "оператор ?! Потом",
            "оператор\n?, далее", "пользователь ?, если"] {
            assert!(explicit_question_operator_mentions(&crate::text::tokenize(text)).is_empty(), "{text}");
        }
    }

    #[test]
    fn reviewed_dotted_references_require_recognized_ascii_shapes() {
        for atom in [
            "Promise.all", "Promise.resolve", "app.service",
            "network-online.target", "backup.timer", "archive.tar",
        ] {
            assert_eq!(classify_atom(atom), Some(TechnicalSpanKind::TechnicalAtom), "{atom}");
        }
        for atom in [
            "promise.all", "Promise.unknown", "hello.world",
            "123.tar", "foo..service", "имя.tar", "app.service,",
        ] {
            assert!(!looks_like_reviewed_dotted_reference(atom), "{atom}");
        }
        assert_eq!(reviewed_dotted_prefix_before_russian_prose("backup.tar,затем"), Some(10));
        assert_eq!(reviewed_dotted_prefix_before_russian_prose("app.service.Сервис"), Some(11));
        for atom in ["word.word,затем", "backup.tarзатем", "archive.tar.gz", "archive.tar,then"] {
            assert_eq!(reviewed_dotted_prefix_before_russian_prose(atom), None, "{atom}");
        }
    }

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
