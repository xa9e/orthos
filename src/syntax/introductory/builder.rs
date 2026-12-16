pub fn introductory_constructions_from_facts<'a>(
    text: &str,
    tokens: &[Token<'a>],
    islands: &SyntacticIslandMap,
) -> Vec<IntroductoryConstruction<'a>> {
    introductory_constructions_for_sentences(tokens, islands, &sentence_spans(text))
}

fn introductory_constructions_for_sentences<'a>(
    tokens: &[Token<'a>],
    islands: &SyntacticIslandMap,
    sentences: &[SentenceSpan],
) -> Vec<IntroductoryConstruction<'a>> {
    let mut out = Vec::new();
    for &sentence in sentences {
        let first = tokens.partition_point(|token| token.span.start < sentence.start);
        let Some(first_word) = tokens.iter().enumerate().skip(first)
            .take_while(|(_, token)| token.span.start < sentence.end).find_map(|(index, token)| {
            (token.kind == TokenKind::Word && sentence.contains(token.span.start)).then_some(index)
        }) else {
            continue;
        };
        for (canonical, words) in STABLE_INITIAL_INTRODUCTORY_PHRASES {
            let Some(indices) = match_introductory_words(tokens, first_word, sentence, words) else {
                continue;
            };
            out.push(build_introductory_construction(
                out.len(),
                tokens,
                sentence,
                canonical,
                &indices,
                islands,
            ));
            break;
        }
    }
    out
}

fn match_introductory_words(
    tokens: &[Token<'_>],
    first_word: usize,
    sentence: SentenceSpan,
    words: &[&str],
) -> Option<Vec<usize>> {
    let mut indices = Vec::with_capacity(words.len());
    let mut current = first_word;
    for (position, expected) in words.iter().enumerate() {
        let token = tokens.get(current)?;
        if token.kind != TokenKind::Word
            || !sentence.contains(token.span.start)
            || lower_ru(token.text) != *expected
        {
            return None;
        }
        indices.push(current);
        if position + 1 < words.len() {
            let next = next_non_ws_index(tokens, current + 1, tokens.len().saturating_sub(1))?;
            if !only_whitespace_token_gap(tokens, current, next) {
                return None;
            }
            current = next;
        }
    }
    Some(indices)
}

fn build_introductory_construction<'a>(
    id: usize,
    tokens: &[Token<'a>],
    sentence: SentenceSpan,
    canonical: &str,
    indices: &[usize],
    islands: &SyntacticIslandMap,
) -> IntroductoryConstruction<'a> {
    let start = indices[0];
    let end = *indices.last().expect("non-empty introductory phrase");
    let phrase_span = Span::new(tokens[start].span.start, tokens[end].span.end);
    let mut blockers = Vec::new();
    let island_id = islands
        .island_for_token(start)
        .filter(|island| island.is_actionable())
        .map(|island| island.id);
    if island_id.is_none()
        || indices.iter().any(|index| {
            islands
                .island_for_token(*index)
                .is_none_or(|island| !island.is_actionable() || Some(island.id) != island_id)
        })
    {
        blockers.push(IntroductoryConstructionBlocker::CrossIsland);
    }

    let after_phrase = next_non_ws_index(tokens, end + 1, tokens.len().saturating_sub(1))
        .filter(|index| sentence.contains(tokens[*index].span.start));
    let (comma_span, continuation_token, separator_gap) = match after_phrase {
        Some(index) if tokens[index].kind == TokenKind::Punctuation && tokens[index].text == "," => {
            let continuation = next_non_ws_index(tokens, index + 1, tokens.len().saturating_sub(1))
                .filter(|next| {
                    sentence.contains(tokens[*next].span.start) && tokens[*next].kind == TokenKind::Word
                });
            if continuation.is_none() {
                blockers.push(IntroductoryConstructionBlocker::MissingContinuation);
            }
            (
                Some(tokens[index].span),
                continuation.map(crate::analysis::TokenIndex::new),
                Span::new(tokens[end].span.end, tokens[index].span.start),
            )
        }
        Some(index) if tokens[index].kind == TokenKind::Word => {
            if !only_whitespace_token_gap(tokens, end, index) {
                blockers.push(IntroductoryConstructionBlocker::UnsafeSeparator);
            }
            (
                None,
                Some(crate::analysis::TokenIndex::new(index)),
                Span::new(tokens[end].span.end, tokens[index].span.start),
            )
        }
        Some(_) => {
            blockers.push(IntroductoryConstructionBlocker::UnsafeSeparator);
            (None, None, Span::new(tokens[end].span.end, tokens[end].span.end))
        }
        None => {
            blockers.push(IntroductoryConstructionBlocker::MissingContinuation);
            (None, None, Span::new(tokens[end].span.end, tokens[end].span.end))
        }
    };
    blockers.sort_unstable();
    blockers.dedup();
    let confidence = if blockers.is_empty() {
        SyntaxConfidence::Strong
    } else {
        SyntaxConfidence::Ambiguous
    };

    IntroductoryConstruction {
        id,
        kind: IntroductoryConstructionKind::StableInitialPhrase,
        canonical: canonical.to_owned(),
        token_range: crate::analysis::TokenRange::new(
            crate::analysis::TokenIndex::new(start),
            crate::analysis::TokenIndex::new(end),
        )
        .expect("introductory phrase token range"),
        tokens: indices.iter().map(|index| tokens[*index].clone()).collect(),
        span: phrase_span,
        comma_span,
        separator_gap,
        continuation_token,
        confidence,
        blockers,
    }
}

fn only_whitespace_token_gap(tokens: &[Token<'_>], left: usize, right: usize) -> bool {
    left < right
        && tokens[(left + 1)..right]
            .iter()
            .all(|token| token.kind == TokenKind::Whitespace)
}
