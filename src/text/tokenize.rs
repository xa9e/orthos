#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Token<'a> {
    pub kind: TokenKind,
    pub text: &'a str,
    pub span: Span,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TokenKind {
    Word,
    Number,
    Whitespace,
    Punctuation,
    Other,
}

pub fn tokenize(text: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut iter = text.char_indices().peekable();

    while let Some((start, ch)) = iter.next() {
        let kind = classify(ch);
        let mut end = start + ch.len_utf8();

        while let Some(&(idx, next)) = iter.peek() {
            if !same_group(kind, next) {
                break;
            }
            iter.next();
            end = idx + next.len_utf8();
        }

        tokens.push(Token {
            kind,
            text: &text[start..end],
            span: Span::new(start, end),
        });
    }

    merge_alphanumeric_technical_words(text, tokens)
}

fn merge_alphanumeric_technical_words<'a>(text: &'a str, tokens: Vec<Token<'a>>) -> Vec<Token<'a>> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut index = 0usize;
    while index < tokens.len() {
        let start = &tokens[index];
        if matches!(start.kind, TokenKind::Word | TokenKind::Number) {
            let mut best_end = None;
            let upper = (index + 4).min(tokens.len());
            for end_index in index + 1..upper {
                let previous = &tokens[end_index - 1];
                let current = &tokens[end_index];
                if previous.span.end != current.span.start
                    || !matches!(current.kind, TokenKind::Word | TokenKind::Number)
                {
                    break;
                }
                let candidate = &text[start.span.start..current.span.end];
                if looks_like_alphanumeric_cyrillic_compound(candidate) {
                    best_end = Some(end_index);
                }
            }
            if let Some(end_index) = best_end {
                let end = tokens[end_index].span.end;
                out.push(Token {
                    kind: TokenKind::Word,
                    text: &text[start.span.start..end],
                    span: Span::new(start.span.start, end),
                });
                index = end_index + 1;
                continue;
            }
        }
        out.push(tokens[index].clone());
        index += 1;
    }
    out
}

fn looks_like_alphanumeric_cyrillic_compound(value: &str) -> bool {
    if let Some((separator_start, separator)) = value
        .char_indices()
        .find(|(_, ch)| matches!(ch, '-' | '‑' | '–'))
    {
        let head_start = separator_start + separator.len_utf8();
        let prefix = &value[..separator_start];
        let head = &value[head_start..];
        return !prefix.is_empty()
            && prefix.chars().all(|ch| ch.is_ascii_alphanumeric())
            && prefix.chars().any(|ch| ch.is_ascii_alphabetic())
            && prefix.chars().any(|ch| ch.is_ascii_digit())
            && !head.is_empty()
            && head.chars().all(char::is_alphabetic)
            && has_cyrillic(head)
            && !has_latin(head);
    }

    let Some(head_start) = value
        .char_indices()
        .find_map(|(index, ch)| (!ch.is_ascii()).then_some(index))
    else {
        return false;
    };
    let prefix = &value[..head_start];
    let head = &value[head_start..];
    !prefix.is_empty()
        && prefix.chars().all(|ch| ch.is_ascii_alphanumeric())
        && prefix.chars().any(|ch| ch.is_ascii_alphabetic())
        && prefix.chars().any(|ch| ch.is_ascii_digit())
        && !head.is_empty()
        && head.chars().all(char::is_alphabetic)
        && has_cyrillic(head)
        && !has_latin(head)
}

pub fn word_tokens(text: &str) -> Vec<Token<'_>> {
    tokenize(text)
        .into_iter()
        .filter(|token| token.kind == TokenKind::Word)
        .collect()
}

fn classify(ch: char) -> TokenKind {
    if ch.is_whitespace() {
        TokenKind::Whitespace
    } else if ch.is_ascii_digit() || matches!(ch, '０'..='９') {
        TokenKind::Number
    } else if ch.is_alphabetic() || is_word_joiner(ch) {
        TokenKind::Word
    } else if is_ru_punctuation(ch) || ch.is_ascii_punctuation() {
        TokenKind::Punctuation
    } else {
        TokenKind::Other
    }
}

fn same_group(kind: TokenKind, ch: char) -> bool {
    match kind {
        TokenKind::Word => ch.is_alphabetic() || is_word_joiner(ch),
        TokenKind::Number => ch.is_ascii_digit() || matches!(ch, '０'..='９'),
        TokenKind::Whitespace => ch.is_whitespace(),
        TokenKind::Punctuation => is_ru_punctuation(ch) || ch.is_ascii_punctuation(),
        TokenKind::Other => classify(ch) == TokenKind::Other,
    }
}

fn is_word_joiner(ch: char) -> bool {
    matches!(ch, '-' | '‑' | '–' | '\'')
}

fn is_ru_punctuation(ch: char) -> bool {
    matches!(ch, '«' | '»' | '—' | '–' | '…' | '“' | '”' | '„')
}
