/// A conservative word-cardinal range followed by a short nominal group.
///
/// The tokenizer intentionally keeps forms such as `два-три` and `два–три`
/// inside one `Word` token. Keeping the range as an explicit syntax candidate
/// exposes the two numeral endpoints without changing generic tokenization for
/// ordinary hyphenated words.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BoundedNumeralRangeCandidate<'a> {
    pub range_token_index: crate::analysis::TokenIndex,
    pub range_token: Token<'a>,
    pub lower: NumeralComponentSlot<'a>,
    pub upper: NumeralComponentSlot<'a>,
    pub group: NominalGroupCandidate<'a>,
    pub span: Span,
    pub confidence: SyntaxConfidence,
    pub blockers: Vec<SyntaxRelationBlocker>,
}

impl<'a> BoundedNumeralRangeCandidate<'a> {
    pub fn is_actionable(&self) -> bool {
        self.confidence.is_actionable()
            && self.blockers.is_empty()
            && self.lower.is_actionable()
            && self.upper.is_actionable()
            && self.group.is_actionable()
    }
}

pub fn bounded_numeral_range_nominal_group_candidates<'a>(
    tokens: &[Token<'a>],
    max_modifiers: usize,
) -> Vec<BoundedNumeralRangeCandidate<'a>> {
    let mut out = Vec::new();

    for (range_index, range_token) in tokens.iter().enumerate() {
        let Some((lower_token, upper_token)) = bounded_numeral_range_endpoints(range_token) else {
            continue;
        };
        let Some(group_start) = following_word_after_plain_gap(tokens, range_index) else {
            continue;
        };
        let range_group_blockers = gap_blockers_after(tokens, range_index);
        for modifier_count in 0..=max_modifiers {
            let Some(group) = nominal_group_from_start(tokens, group_start, modifier_count) else {
                continue;
            };
            let blockers = merge_blockers(range_group_blockers.clone(), group.blockers.clone());
            let confidence = confidence_from_blockers(&blockers);
            let token_index = crate::analysis::TokenIndex::new(range_index);
            out.push(BoundedNumeralRangeCandidate {
                range_token_index: token_index,
                range_token: range_token.clone(),
                lower: NumeralComponentSlot {
                    token_index,
                    component_class: numeral_component_class_for_surface(lower_token.text),
                    span: lower_token.span,
                    token: lower_token.clone(),
                    confidence,
                    blockers: blockers.clone(),
                },
                upper: NumeralComponentSlot {
                    token_index,
                    component_class: numeral_component_class_for_surface(upper_token.text),
                    span: upper_token.span,
                    token: upper_token.clone(),
                    confidence,
                    blockers: blockers.clone(),
                },
                span: Span::new(range_token.span.start, group.span.end),
                group,
                confidence,
                blockers,
            });
        }
    }

    out
}

/// Split one tokenizer word into exactly two alphabetic range endpoints.
/// Digits, mixed word/digit forms, em-dash-separated clauses, and multi-dash
/// shapes remain outside this conservative slice.
pub fn bounded_numeral_range_endpoints<'a>(
    token: &Token<'a>,
) -> Option<(Token<'a>, Token<'a>)> {
    if token.kind != TokenKind::Word {
        return None;
    }

    let mut separators = token
        .text
        .char_indices()
        .filter(|(_, ch)| matches!(ch, '-' | '‑' | '–'));
    let (separator_start, separator) = separators.next()?;
    if separators.next().is_some() {
        return None;
    }
    let upper_start = separator_start + separator.len_utf8();
    let lower_text = &token.text[..separator_start];
    let upper_text = &token.text[upper_start..];
    if lower_text.is_empty()
        || upper_text.is_empty()
        || !lower_text.chars().all(char::is_alphabetic)
        || !upper_text.chars().all(char::is_alphabetic)
    {
        return None;
    }

    Some((
        Token {
            kind: TokenKind::Word,
            text: lower_text,
            span: Span::new(token.span.start, token.span.start + separator_start),
        },
        Token {
            kind: TokenKind::Word,
            text: upper_text,
            span: Span::new(token.span.start + upper_start, token.span.end),
        },
    ))
}
