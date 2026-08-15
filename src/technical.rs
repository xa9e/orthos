//! Technical-text context for Russian proofreading.
//!
//! Orthos should keep checking Russian prose around code and IT terminology,
//! but it must not reinterpret technical notation as broken Russian punctuation.

use crate::issue::Span;
use crate::text::{Token, TokenKind, has_cyrillic, has_latin, lower_ru};
use once_cell::sync::Lazy;
use std::collections::HashSet;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TechnicalSpanKind {
    InlineCode,
    FrontMatter,
    HtmlComment,
    FencedCode,
    IndentedCode,
    MarkdownSyntax,
    MarkdownDestination,
    Url,
    EmailOrCoordinate,
    PathOrIdentifier,
    TechnicalAtom,
    MorphologicalCompound,
    ForeignPhrase,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TechnicalSpan {
    pub span: Span,
    pub kind: TechnicalSpanKind,
}

include!("technical/lexical.rs");

pub fn technical_spans(text: &str, tokens: &[Token<'_>]) -> Vec<TechnicalSpan> {
    let mut spans = inline_code_spans(text);
    spans.extend(markdown_front_matter_spans(text));
    spans.extend(markdown_html_comment_spans(text));
    spans.extend(markdown_fenced_code_spans(text));
    spans.extend(markdown_indented_code_spans(text));
    spans.extend(markdown_task_checkbox_spans(text));
    spans.extend(markdown_destination_spans(text));
    spans.extend(technical_atom_spans(text));
    spans.extend(foreign_phrase_spans(text, tokens));
    spans.sort_by_key(|item| (item.span.start, item.span.end, kind_rank(item.kind)));
    spans.dedup();
    spans
}

pub fn span_overlaps_technical(spans: &[TechnicalSpan], span: Span) -> bool {
    spans
        .iter()
        .any(|item| span.start < item.span.end && item.span.start < span.end)
}

pub fn span_overlaps_grammar_opaque(spans: &[TechnicalSpan], span: Span) -> bool {
    spans.iter().any(|item| {
        item.kind.is_grammar_opaque() && span.start < item.span.end && item.span.start < span.end
    })
}

pub fn span_within_grammar_opaque(spans: &[TechnicalSpan], span: Span) -> bool {
    spans.iter().any(|item| {
        item.kind.is_grammar_opaque() && item.span.start <= span.start && span.end <= item.span.end
    })
}

impl TechnicalSpanKind {
    fn is_grammar_opaque(self) -> bool {
        matches!(
            self,
            Self::InlineCode
                | Self::FrontMatter
                | Self::HtmlComment
                | Self::FencedCode
                | Self::IndentedCode
                | Self::MarkdownSyntax
                | Self::MarkdownDestination
                | Self::Url
                | Self::EmailOrCoordinate
                | Self::PathOrIdentifier
                | Self::ForeignPhrase
        )
    }
}

pub fn offset_in_technical(spans: &[TechnicalSpan], offset: usize) -> bool {
    spans
        .iter()
        .any(|item| item.span.start <= offset && offset < item.span.end)
}

pub fn is_markdown_non_sentence_block(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    let first_line = trimmed.lines().next().unwrap_or(trimmed).trim_start();
    let last_line = trimmed
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or(trimmed)
        .trim_start();
    if markdown_fragment_line_syntax(last_line) {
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
}

fn markdown_fragment_line_syntax(value: &str) -> bool {
    markdown_atx_heading(value)
        || value.starts_with('>')
        || value.starts_with(": ")
        || value.starts_with("<!--")
        || (value.starts_with('|') && value.matches('|').count() >= 2)
        || markdown_unordered_list_item(value)
        || markdown_ordered_list_item(value)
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
}

pub fn is_pure_latin_word(value: &str) -> bool {
    let mut letters = 0usize;
    for ch in value.chars() {
        if ch.is_ascii_alphabetic() {
            letters += 1;
        } else if !matches!(ch, '\'' | '-' | '‑' | '–') {
            return false;
        }
    }
    letters >= 2 && has_latin(value) && !has_cyrillic(value)
}

/// Mixed scripts separated by an explicit compound boundary are intentional in
/// common forms such as `API-шлюз`, `JSON-файл`, and `ГОСТ-ISO`.
pub fn is_intentional_mixed_script_compound(value: &str) -> bool {
    if !has_latin(value) || !has_cyrillic(value) {
        return false;
    }
    if !value.chars().any(is_compound_separator) {
        return false;
    }

    let mut saw_latin = false;
    let mut saw_cyrillic = false;
    for part in value
        .split(is_compound_separator)
        .filter(|part| !part.is_empty())
    {
        let latin = has_latin(part);
        let cyrillic = has_cyrillic(part);
        if latin && cyrillic {
            return false;
        }
        saw_latin |= latin;
        saw_cyrillic |= cyrillic;
    }
    saw_latin && saw_cyrillic
}

include!("technical/markdown_detection.rs");
include!("technical/detection.rs");
