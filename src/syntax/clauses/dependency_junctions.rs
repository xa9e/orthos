#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ClauseJunctionResolution {
    SeparableNestedClause,
    TightCorrelative,
    Unresolved,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ClauseJunctionBlocker {
    MissingInnerPredicate,
    MissingClosingComma,
    MissingContinuationPredicate,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ClauseJunction<'a> {
    pub id: usize,
    pub outer_marker: ClauseMarker,
    pub inner_marker: ClauseMarker,
    pub inner_predicate: Option<ClauseTerm<'a>>,
    pub continuation_predicate: Option<ClauseTerm<'a>>,
    pub opening_comma_span: Option<Span>,
    pub closing_comma_span: Option<Span>,
    pub correlative: Option<Token<'a>>,
    pub resolution: ClauseJunctionResolution,
    pub confidence: SyntaxConfidence,
    pub blockers: Vec<ClauseJunctionBlocker>,
}

impl<'a> ClauseJunction<'a> {
    pub fn is_actionable(&self) -> bool {
        self.confidence.is_actionable()
            && self.blockers.is_empty()
            && self.resolution != ClauseJunctionResolution::Unresolved
    }

    pub fn requires_opening_comma(&self) -> bool {
        self.is_actionable()
            && self.resolution == ClauseJunctionResolution::SeparableNestedClause
            && self.opening_comma_span.is_none()
    }
}

fn clause_junctions_for_sentence<'a>(
    id_offset: usize,
    sentence: SentenceSpan,
    text: &str,
    tokens: &[Token<'a>],
    links: &[ClauseDependencyLink<'a>],
    predicates: &[&PredicateCore<'a>],
) -> Vec<ClauseJunction<'a>> {
    let mut out = Vec::new();
    for pair in links.windows(2) {
        let [outer, inner] = pair else { continue };
        if outer.resolution != ClauseDependencyResolution::NestedRightContext
            || !inner
                .blockers
                .contains(&ClauseDependencyBlocker::UnresolvedParentMarker)
            || !junction_gap_is_simple(text, outer.marker.span.end, inner.marker.span.start)
        {
            continue;
        }
        out.push(build_clause_junction(
            id_offset + out.len(),
            sentence,
            text,
            tokens,
            outer,
            inner,
            predicates,
        ));
    }
    out
}

fn build_clause_junction<'a>(
    id: usize,
    sentence: SentenceSpan,
    text: &str,
    tokens: &[Token<'a>],
    outer: &ClauseDependencyLink<'a>,
    inner: &ClauseDependencyLink<'a>,
    predicates: &[&PredicateCore<'a>],
) -> ClauseJunction<'a> {
    let mut blockers = Vec::new();
    let inner_predicate = inner
        .dependent_predicate
        .as_ref()
        .or(inner.boundary_evidence_predicate.as_ref());
    if inner_predicate.is_none() {
        blockers.push(ClauseJunctionBlocker::MissingInnerPredicate);
    }

    let opening_comma_span = comma_span_in_simple_gap(
        text,
        outer.marker.span.end,
        inner.marker.span.start,
    );
    let closing_comma_span = inner_predicate.and_then(|predicate| {
        tokens
            .iter()
            .filter(|token| {
                token.kind == TokenKind::Punctuation
                    && token.text == ","
                    && predicate.token.span.end <= token.span.start
                    && token.span.end <= sentence.end
            })
            .min_by_key(|token| token.span.start)
            .map(|token| token.span)
    });
    if closing_comma_span.is_none() {
        blockers.push(ClauseJunctionBlocker::MissingClosingComma);
    }

    let continuation = closing_comma_span.and_then(|comma| {
        predicates
            .iter()
            .copied()
            .filter(|core| comma.end <= core.predicate.token.span.start)
            .min_by_key(|core| core.predicate.token.span.start)
    });
    if continuation.is_none() {
        blockers.push(ClauseJunctionBlocker::MissingContinuationPredicate);
    }
    let correlative = match (closing_comma_span, continuation) {
        (Some(comma), Some(continuation)) => first_correlative_between(
            tokens,
            comma.end,
            continuation.predicate.token.span.start,
        ),
        _ => None,
    };

    blockers.sort_unstable();
    blockers.dedup();
    let resolution = if !blockers.is_empty() {
        ClauseJunctionResolution::Unresolved
    } else if correlative.is_some() {
        ClauseJunctionResolution::TightCorrelative
    } else {
        ClauseJunctionResolution::SeparableNestedClause
    };
    let confidence = if resolution == ClauseJunctionResolution::Unresolved {
        SyntaxConfidence::Weak
    } else {
        SyntaxConfidence::Strong
    };

    ClauseJunction {
        id,
        outer_marker: outer.marker.clone(),
        inner_marker: inner.marker.clone(),
        inner_predicate: inner_predicate.cloned(),
        continuation_predicate: continuation.map(predicate_term_from_core),
        opening_comma_span,
        closing_comma_span,
        correlative,
        resolution,
        confidence,
        blockers,
    }
}

fn junction_gap_is_simple(text: &str, start: usize, end: usize) -> bool {
    start <= end
        && text[start..end]
            .chars()
            .all(|ch| ch.is_whitespace() || ch == ',')
        && text[start..end].chars().filter(|ch| *ch == ',').count() <= 1
}

fn comma_span_in_simple_gap(text: &str, start: usize, end: usize) -> Option<Span> {
    text[start..end]
        .char_indices()
        .find(|(_, ch)| *ch == ',')
        .map(|(offset, ch)| Span::new(start + offset, start + offset + ch.len_utf8()))
}

fn first_correlative_between<'a>(
    tokens: &[Token<'a>],
    start: usize,
    end: usize,
) -> Option<Token<'a>> {
    tokens
        .iter()
        .filter(|token| token.kind == TokenKind::Word && start <= token.span.start && token.span.end <= end)
        .find(|token| matches!(lower_ru(token.text).as_str(), "то" | "так" | "но"))
        .cloned()
}
