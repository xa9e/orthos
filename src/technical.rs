//! Technical-text context for Russian proofreading.
//!
//! Orthos should keep checking Russian prose around code and IT terminology,
//! but it must not reinterpret technical notation as broken Russian punctuation.

use crate::issue::Span;
use crate::text::{Token, TokenKind, has_cyrillic, has_latin, lower_ru};
use once_cell::sync::Lazy;
use std::collections::HashSet;

mod markdown_image;
use markdown_image::is_standalone_markdown_image_line;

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

include!("technical/markdown_structure.rs");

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
