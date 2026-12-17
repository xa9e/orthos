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
    spans.extend(quoted_assignment_spans(text));
    spans.extend(markdown_front_matter_spans(text));
    spans.extend(markdown_html_comment_spans(text));
    spans.extend(markdown_fenced_code_spans(text));
    spans.extend(markdown_indented_code_spans(text));
    spans.extend(markdown_task_checkbox_spans(text));
    spans.extend(markdown_destination_spans(text));
    spans.extend(technical_atom_spans(text));
    spans.extend(explicit_question_operator_mentions(tokens));
    spans.extend(foreign_phrase_spans(text, tokens));
    spans.sort_by_key(|item| (item.span.start, item.span.end, kind_rank(item.kind)));
    spans.dedup();
    spans
}

/// Immutable index for boolean interval queries. Prefix maxima retain nested
/// intervals and preserve the original strict/inclusive boundary predicates.
#[derive(Debug, Default)]
pub(crate) struct TechnicalSpanIndex {
    all: SpanPrefixIndex,
    opaque: SpanPrefixIndex,
}

#[derive(Debug, Default)]
struct SpanPrefixIndex {
    starts: Vec<usize>,
    max_ends: Vec<usize>,
}

impl SpanPrefixIndex {
    fn push(&mut self, span: Span) {
        self.starts.push(span.start);
        self.max_ends
            .push(self.max_ends.last().copied().unwrap_or(0).max(span.end));
    }

    fn overlaps(&self, span: Span) -> bool {
        let count = self.starts.partition_point(|&start| start < span.end);
        count > 0 && self.max_ends[count - 1] > span.start
    }

    fn max_end_at(&self, offset: usize) -> Option<usize> {
        let count = self.starts.partition_point(|&start| start <= offset);
        count.checked_sub(1).map(|index| self.max_ends[index])
    }
}

impl TechnicalSpanIndex {
    pub(crate) fn new(spans: &[TechnicalSpan]) -> Self {
        let mut index = Self::default();
        debug_assert!(
            spans
                .windows(2)
                .all(|pair| pair[0].span.start <= pair[1].span.start)
        );
        for item in spans {
            index.all.push(item.span);
            if item.kind.is_grammar_opaque() {
                index.opaque.push(item.span);
            }
        }
        index
    }

    pub(crate) fn overlaps(&self, span: Span) -> bool {
        self.all.overlaps(span)
    }

    pub(crate) fn overlaps_opaque(&self, span: Span) -> bool {
        self.opaque.overlaps(span)
    }

    pub(crate) fn within_opaque(&self, span: Span) -> bool {
        self.opaque
            .max_end_at(span.start)
            .is_some_and(|end| span.end <= end)
    }

    pub(crate) fn contains_offset(&self, offset: usize) -> bool {
        self.all.max_end_at(offset).is_some_and(|end| offset < end)
    }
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

/// Permit evidence to cross a plain foreign-language phrase, without
/// permitting edits to it. Every opaque overlap must be fully contained
/// in the allowed interior and consist only of space-separated Latin
/// words. Code, URLs, identifiers, punctuation and newlines stay barriers.
pub(crate) fn only_plain_foreign_overlaps(
    text: &str,
    spans: &[TechnicalSpan],
    evidence: Span,
    interior: Span,
) -> bool {
    let mut found = false;
    for item in spans.iter().filter(|item| {
        item.kind.is_grammar_opaque()
            && evidence.start < item.span.end
            && item.span.start < evidence.end
    }) {
        if item.kind != TechnicalSpanKind::ForeignPhrase
            || item.span.start < interior.start
            || item.span.end > interior.end
        {
            return false;
        }
        let Some(value) = text.get(item.span.start..item.span.end) else {
            return false;
        };
        if value.contains(['\r', '\n'])
            || !value
                .chars()
                .all(|ch| ch.is_ascii_alphabetic() || ch == ' ' || ch == '\t')
            || value.split_whitespace().count() < 2
        {
            return false;
        }
        found = true;
    }
    found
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

#[cfg(test)]
mod foreign_overlap_tests {
    use super::*;

    #[test]
    fn plain_foreign_permission_requires_every_opaque_span_to_be_safe() {
        let text = "А leader lease Б";
        let start = text.find("leader").unwrap();
        let end = start + "leader lease".len();
        let foreign = TechnicalSpan {
            kind: TechnicalSpanKind::ForeignPhrase,
            span: Span::new(start, end),
        };
        let evidence = Span::new(0, text.len());
        let interior = Span::new(start, end);
        assert!(only_plain_foreign_overlaps(
            text,
            &[foreign],
            evidence,
            interior
        ));
        assert!(!only_plain_foreign_overlaps(text, &[], evidence, interior));
        assert!(!only_plain_foreign_overlaps(
            text,
            &[foreign],
            evidence,
            Span::new(start + 1, end)
        ));
        assert!(!only_plain_foreign_overlaps(
            text,
            &[
                foreign,
                TechnicalSpan {
                    kind: TechnicalSpanKind::InlineCode,
                    span: interior
                }
            ],
            evidence,
            interior
        ));
        assert!(!only_plain_foreign_overlaps(
            text,
            &[
                foreign,
                TechnicalSpan {
                    kind: TechnicalSpanKind::Url,
                    span: interior
                }
            ],
            evidence,
            interior
        ));
        for text in [
            "leader,lease",
            "leader/lease",
            "leader\nlease",
            "leader-lease",
            "leader",
        ] {
            let span = Span::new(0, text.len());
            assert!(
                !only_plain_foreign_overlaps(
                    text,
                    &[TechnicalSpan {
                        kind: TechnicalSpanKind::ForeignPhrase,
                        span
                    }],
                    span,
                    span
                ),
                "{text:?}"
            );
        }
    }
}
