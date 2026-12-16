use crate::issue::{Position, Span};

include!("text/tokenize.rs");

#[derive(Debug, Clone)]
pub struct LineIndex<'a> {
    text: &'a str,
    starts: Vec<usize>,
    line_char_starts: Vec<usize>,
    char_checkpoints: Vec<(usize, usize)>,
    excerpt_boundaries: Vec<usize>,
}

impl<'a> LineIndex<'a> {
    pub fn new(text: &'a str) -> Self {
        let mut starts = vec![0];
        let mut line_char_starts = vec![0];
        let mut char_checkpoints = vec![(0, 0)];
        let mut excerpt_boundaries = Vec::new();
        for (char_index, (idx, ch)) in text.char_indices().enumerate() {
            if char_index != 0 && char_index.is_multiple_of(64) {
                char_checkpoints.push((idx, char_index));
            }
            if ch == '\n' {
                starts.push(idx + 1);
                line_char_starts.push(char_index + 1);
            }
            if is_excerpt_boundary(ch) {
                excerpt_boundaries.push(idx);
            }
        }
        Self {
            text,
            starts,
            line_char_starts,
            char_checkpoints,
            excerpt_boundaries,
        }
    }

    pub fn position(&self, byte_offset: usize) -> Position {
        let safe_offset = floor_char_boundary(self.text, byte_offset.min(self.text.len()));
        let line_zero = match self.starts.binary_search(&safe_offset) {
            Ok(idx) => idx,
            Err(idx) => idx.saturating_sub(1),
        };
        let checkpoint_index = self
            .char_checkpoints
            .partition_point(|&(offset, _)| offset <= safe_offset)
            - 1;
        let (checkpoint, chars_before) = self.char_checkpoints[checkpoint_index];
        let char_offset = chars_before + self.text[checkpoint..safe_offset].chars().count();
        Position {
            line: line_zero + 1,
            column: char_offset - self.line_char_starts[line_zero] + 1,
        }
    }

    pub(crate) fn excerpt(&self, span: Span) -> String {
        let start = floor_char_boundary(self.text, span.start.min(self.text.len()));
        let end = ceil_char_boundary(self.text, span.end.min(self.text.len()));
        let left = self
            .excerpt_boundaries
            .partition_point(|&offset| offset < start);
        let right = self
            .excerpt_boundaries
            .partition_point(|&offset| offset < end);
        let before = left
            .checked_sub(1)
            .map_or(0, |index| self.excerpt_boundaries[index] + 1);
        let after = self
            .excerpt_boundaries
            .get(right)
            .map_or(self.text.len(), |offset| offset + 1);
        self.text[before..after].trim().to_owned()
    }

    pub fn line_count(&self) -> usize {
        self.starts.len()
    }
}

pub fn excerpt(text: &str, span: Span) -> String {
    let start = floor_char_boundary(text, span.start.min(text.len()));
    let end = ceil_char_boundary(text, span.end.min(text.len()));
    let before = text[..start]
        .rfind(is_excerpt_boundary)
        .map(|i| i + 1)
        .unwrap_or(0);
    let after = text[end..]
        .find(is_excerpt_boundary)
        .map(|i| end + i + 1)
        .unwrap_or(text.len());
    text[before..after].trim().to_owned()
}

fn is_excerpt_boundary(ch: char) -> bool {
    matches!(ch, '.' | '!' | '?' | '\n')
}

pub fn previous_non_ws<'t, 's>(tokens: &'s [Token<'t>], idx: usize) -> Option<&'s Token<'t>> {
    tokens[..idx]
        .iter()
        .rev()
        .find(|t| t.kind != TokenKind::Whitespace)
}

pub fn next_non_ws<'t, 's>(tokens: &'s [Token<'t>], idx: usize) -> Option<&'s Token<'t>> {
    tokens[idx + 1..]
        .iter()
        .find(|t| t.kind != TokenKind::Whitespace)
}

pub fn lower_ru(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).collect::<String>()
}

/// Folds `ё` to `е`. Russian text routinely omits `ё`, so dictionary lookup
/// must treat the two spellings as one key space.
pub fn fold_yo(s: &str) -> String {
    s.replace('ё', "е")
}

/// Canonical lexicon lookup key: lowercased with `ё` folded to `е`.
pub fn morph_lookup_key(s: &str) -> String {
    fold_yo(&lower_ru(s))
}

pub fn normalize_word(word: &str) -> String {
    word.chars()
        .filter(|ch| ch.is_alphabetic() || *ch == '-')
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn first_char_is_lowercase(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_lowercase())
}

pub fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    first.to_uppercase().collect::<String>() + chars.as_str()
}

pub fn uppercase_first(value: &str) -> String {
    capitalize_first(value)
}

pub fn is_cyrillic(ch: char) -> bool {
    matches!(ch,
        '\u{0400}'..='\u{04FF}' |
        '\u{0500}'..='\u{052F}' |
        '\u{2DE0}'..='\u{2DFF}' |
        '\u{A640}'..='\u{A69F}'
    )
}

pub fn has_cyrillic(value: &str) -> bool {
    value.chars().any(is_cyrillic)
}

pub fn has_latin(value: &str) -> bool {
    value.chars().any(|ch| ch.is_ascii_alphabetic())
}

pub fn starts_with_lowercase_letter(value: &str) -> bool {
    value.chars().next().is_some_and(|ch| ch.is_lowercase())
}

pub fn char_before(text: &str, byte_index: usize) -> Option<(usize, char)> {
    let idx = floor_char_boundary(text, byte_index.min(text.len()));
    text[..idx].char_indices().next_back()
}

pub fn char_after(text: &str, byte_index: usize) -> Option<(usize, char)> {
    if byte_index > text.len() || !text.is_char_boundary(byte_index) {
        return None;
    }
    text[byte_index..]
        .char_indices()
        .next()
        .map(|(idx, ch)| (byte_index + idx, ch))
}

pub fn prev_non_ws_char(text: &str, byte_index: usize) -> Option<(usize, char)> {
    let idx = floor_char_boundary(text, byte_index.min(text.len()));
    text[..idx]
        .char_indices()
        .rev()
        .find(|(_, ch)| !ch.is_whitespace())
}

pub fn next_non_ws_char(text: &str, byte_index: usize) -> Option<(usize, char)> {
    if byte_index > text.len() || !text.is_char_boundary(byte_index) {
        return None;
    }
    text[byte_index..]
        .char_indices()
        .find(|(_, ch)| !ch.is_whitespace())
        .map(|(idx, ch)| (byte_index + idx, ch))
}

pub fn is_sentence_boundary(ch: char) -> bool {
    matches!(ch, '.' | '!' | '?' | '…' | '\n')
}

pub fn is_punctuation_requiring_space_after(ch: char) -> bool {
    matches!(ch, ',' | ';' | ':' | '!' | '?' | '…' | '.')
}

pub fn is_space_forbidden_before(ch: char) -> bool {
    matches!(
        ch,
        ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '»' | '.'
    )
}

pub fn floor_char_boundary(text: &str, mut idx: usize) -> usize {
    idx = idx.min(text.len());
    while idx > 0 && !text.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

pub fn ceil_char_boundary(text: &str, mut idx: usize) -> usize {
    idx = idx.min(text.len());
    while idx < text.len() && !text.is_char_boundary(idx) {
        idx += 1;
    }
    idx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn char_columns_are_not_byte_columns() {
        let idx = LineIndex::new("Я ё");
        assert_eq!(idx.position("Я ".len()).column, 3);
    }

    #[test]
    fn detects_mixed_alphabet_words() {
        assert!(has_cyrillic("мaма"));
        assert!(has_latin("мaма"));
    }

    #[test]
    fn tokenizer_keeps_alphanumeric_technical_compounds_whole() {
        let text = "S3-бакет K8s-нода 3D-модель L3-коммутатор 2026-год 1-й";
        let tokens = tokenize(text);
        let rendered = tokens
            .iter()
            .filter(|token| token.kind != TokenKind::Whitespace)
            .map(|token| (token.kind, token.text))
            .collect::<Vec<_>>();
        assert_eq!(
            rendered,
            vec![
                (TokenKind::Word, "S3-бакет"),
                (TokenKind::Word, "K8s-нода"),
                (TokenKind::Word, "3D-модель"),
                (TokenKind::Word, "L3-коммутатор"),
                (TokenKind::Number, "2026"),
                (TokenKind::Word, "-год"),
                (TokenKind::Number, "1"),
                (TokenKind::Word, "-й"),
            ]
        );
    }
}

/// A lowercase search view with a mapping back to original UTF-8 boundaries.
/// Unicode lowercase can expand a character (e.g. İ) or change its byte width.
pub(crate) struct LowercaseText {
    text: String,
    boundaries: Option<Vec<(usize, usize)>>,
}

impl LowercaseText {
    pub(crate) fn new(original: &str) -> Self {
        let text = lower_ru(original);
        let same_width = original.chars().all(|ch| {
            ch.to_lowercase().map(char::len_utf8).sum::<usize>() == ch.len_utf8()
                && ch.to_lowercase().count() == 1
        });
        let boundaries = (!same_width).then(|| {
            let mut offset = 0;
            let mut map = Vec::new();
            for (index, ch) in original.char_indices() {
                map.push((offset, index));
                offset += ch.to_lowercase().map(char::len_utf8).sum::<usize>();
            }
            map.push((offset, original.len()));
            map
        });
        Self { text, boundaries }
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.text
    }

    pub(crate) fn original_span(&self, start: usize, end: usize) -> Option<crate::issue::Span> {
        let translate = |offset| {
            if let Some(map) = &self.boundaries {
                map.binary_search_by_key(&offset, |(lower, _)| *lower)
                    .ok()
                    .map(|index| map[index].1)
            } else {
                self.text.is_char_boundary(offset).then_some(offset)
            }
        };
        Some(crate::issue::Span::new(translate(start)?, translate(end)?))
    }
}

/// Reviewed lowercase abbreviation stems shared by sentence segmentation
/// and conservative punctuation diagnostics. This is not a normative spacing list.
pub(crate) fn is_known_dotted_abbreviation_word(word: &str) -> bool {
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

#[cfg(test)]
mod performance_excerpt_tests {
    use super::*;

    #[test]
    fn indexed_excerpt_matches_existing_scanner() {
        let text = "А. Ёж🙂!\n\nЧто? длинная строка";
        let index = LineIndex::new(text);
        for start in 0..=text.len() {
            for end in start..=text.len() {
                let span = Span::new(start, end);
                assert_eq!(index.excerpt(span), excerpt(text, span));
            }
        }
    }
}
