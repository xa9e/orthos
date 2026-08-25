fn infer_common_initial_element<'a>(
    sentence: SentenceSpan,
    conjunction_index: usize,
    source: &ClauseCoordinationSource<'_, 'a>,
    left: &PredicateCore<'a>,
    right: &PredicateCore<'a>,
    left_subject: Option<&MorphosyntacticTerm<'a>>,
    _right_subject: Option<&MorphosyntacticTerm<'a>>,
) -> Option<ClauseCommonElement<'a>> {
    let tokens = source.tokens;
    let ambiguity = source.ambiguity;
    let left_start = left_subject
        .map(|subject| subject.token.span.start.min(left.predicate.token.span.start))
        .unwrap_or(left.predicate.token.span.start);
    if let Some(construction) = source.introductory_constructions.iter().find(|construction| {
        construction.is_actionable()
            && construction.comma_span.is_some()
            && construction.span.start == sentence.start
            && construction.continuation_token.is_some_and(|continuation| {
                left_subject
                    .is_some_and(|subject| subject.token_index == continuation)
                    || (left_subject.is_none()
                        && continuation.get() <= left.predicate.token_index.get())
            })
    }) {
        return Some(ClauseCommonElement {
            kind: ClauseCommonElementKind::InitialIntroductoryConstruction,
            token_index: construction.token_range.start(),
            token: construction.tokens[0].clone(),
            span: construction.span,
            surface: construction.canonical.clone(),
            analyses: Vec::new(),
            source_dependency_link: None,
            source_prepositional_scope: None,
            source_introductory_construction: Some(construction.id),
        });
    }
    if let Some(common) = infer_common_initial_subordinate_clause(
        sentence,
        tokens,
        source.clause_dependencies,
        source.text,
        left,
        right,
        left_start,
    ) {
        return Some(common);
    }
    let prefix_words = tokens
        .iter()
        .enumerate()
        .filter(|(_, token)| {
            token.kind == TokenKind::Word
                && sentence.start <= token.span.start
                && token.span.end <= left_start
        })
        .collect::<Vec<_>>();
    if let (Some((first_index, first)), Some((_, last))) =
        (prefix_words.first(), prefix_words.last())
        && let Some(scope) = source.prepositional_scopes.iter().find(|scope| {
            scope.is_actionable()
                && scope.preposition_token.get() == *first_index
                && scope.span.start == first.span.start
                && scope.span.end == last.span.end
                && scope.span.end <= left_start
        })
    {
        return Some(ClauseCommonElement {
            kind: ClauseCommonElementKind::InitialPrepositionalPhrase,
            token_index: scope.preposition_token,
            token: scope.preposition.clone(),
            span: scope.span,
            surface: source.text[scope.span.start..scope.span.end].to_owned(),
            analyses: scope.nominal_group.head().analyses().to_vec(),
            source_dependency_link: None,
            source_prepositional_scope: Some(scope.id),
            source_introductory_construction: None,
        });
    }
    match prefix_words.as_slice() {
        [(token_index, token)] if *token_index < conjunction_index => {
            let analyses = ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(*token_index))
                .to_vec();
            readings_prove_adverbial_surface(&analyses).then(|| ClauseCommonElement {
                kind: ClauseCommonElementKind::InitialAdverbial,
                token_index: crate::analysis::TokenIndex::new(*token_index),
                token: (*token).clone(),
                span: token.span,
                surface: token.text.to_owned(),
                analyses,
                source_dependency_link: None,
                source_prepositional_scope: None,
                source_introductory_construction: None,
            })
        }
        _ => None,
    }
}

fn right_has_own_initial_modifier(
    conjunction_index: usize,
    source: &ClauseCoordinationSource<'_, '_>,
    right: &PredicateCore<'_>,
    right_subject: Option<&MorphosyntacticTerm<'_>>,
) -> bool {
    let tokens = source.tokens;
    let ambiguity = source.ambiguity;
    let right_start = right_subject
        .map(|subject| subject.token.span.start.min(right.predicate.token.span.start))
        .unwrap_or(right.predicate.token.span.start);
    let words = ((conjunction_index + 1)..right.predicate.token_index.get())
        .filter(|index| {
            let token = &tokens[*index];
            token.kind == TokenKind::Word && token.span.start < right_start
        })
        .collect::<Vec<_>>();
    if source.prepositional_scopes.iter().any(|scope| {
        scope.is_actionable()
            && scope.preposition_token.get() > conjunction_index
            && scope.span.end <= right_start
    }) {
        return true;
    }
    if words.iter().any(|index| {
        readings_prove_adverbial_surface(
            ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(*index)),
        )
    }) {
        return true;
    }
    false
}

fn readings_prove_adverbial_surface(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    if analyses.is_empty()
        || analyses.iter().any(|analysis| analysis.supports_subject_predicate_agreement())
    {
        return false;
    }
    let has_adverb = analyses
        .iter()
        .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Adverb);
    let instrumental_nominal = analyses.iter().all(|analysis| {
        analysis.pos == crate::morph::PartOfSpeech::Noun
            && analysis.features.case == Some(crate::morph::Case::Instrumental)
    });
    has_adverb || instrumental_nominal
}

fn separator_before_conjunction(
    tokens: &[Token<'_>],
    conjunction_index: usize,
) -> (Option<Span>, bool, Span) {
    let conjunction_start = tokens[conjunction_index].span.start;
    let Some(index) = (0..conjunction_index)
        .rev()
        .find(|index| tokens[*index].kind != TokenKind::Whitespace)
    else {
        return (None, false, Span::new(conjunction_start, conjunction_start));
    };
    let token = &tokens[index];
    let gap = Span::new(token.span.end, conjunction_start);
    if token.kind != TokenKind::Punctuation {
        return (None, false, gap);
    }
    if token.text == "," {
        (Some(token.span), false, gap)
    } else {
        (None, true, gap)
    }
}
