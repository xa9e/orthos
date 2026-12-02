fn clause_subject_context_is_safe(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    subject_index: usize,
    predicate_index: usize,
) -> bool {
    if subject_is_split_causal_clause_marker(tokens, subject_index, &|index| {
        ambiguity
            .analyses_for_token(crate::analysis::TokenIndex::new(index))
            .to_vec()
    }) {
        return false;
    }
    if subject_candidate_is_final_member_of_nominal_list(
        tokens,
        subject_index,
        predicate_index,
        &|token_index| ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(token_index)).to_vec(),
    ) {
        return false;
    }

    if subject_is_head_of_prepositional_nominal_group(
        tokens,
        subject_index,
        &|token_index| {
            ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(token_index))
                .to_vec()
        },
    ) {
        return false;
    }

    if subject_candidate_has_competing_nominal_structure(
        tokens,
        subject_index,
        predicate_index,
        ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(subject_index)),
        &|token_index| ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(token_index)).to_vec(),
    ) {
        return false;
    }

    if tokens[subject_index + 1..predicate_index]
        .iter()
        .enumerate()
        .any(|(offset, token)| {
            let token_index = subject_index + 1 + offset;
            (token.kind == TokenKind::Word
                && (is_coordination_conjunction(token.text)
                    || ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(token_index)).iter().any(|analysis| {
                        analysis
                            .features
                            .grammemes
                            .contains(&crate::morph::Grammeme::ProperName)
                    })))
                || (token.kind == TokenKind::Punctuation
                    && token.text.chars().any(|ch| matches!(ch, ',' | ':' | ';' | '—')))
        })
    {
        return false;
    }

    if let Some(previous_index) = previous_non_space_token(tokens, subject_index) {
        let previous = &tokens[previous_index];
        if previous.kind == TokenKind::Word
            && (is_coordination_conjunction(previous.text)
                || crate::morph::is_known_russian_preposition(previous.text))
        {
            return false;
        }
    }

    let subject_is_proper = ambiguity
        .analyses_for_token(crate::analysis::TokenIndex::new(subject_index))
        .iter()
        .any(|analysis| {
            analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::ProperName)
        });
    if !subject_is_proper {
        return true;
    }
    previous_word_token(tokens, subject_index).is_none_or(|previous_word_index| {
        !only_whitespace_between(tokens, previous_word_index, subject_index)
            || !ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(previous_word_index))
                .iter()
                .any(|analysis| {
                    analysis
                        .features
                        .grammemes
                        .contains(&crate::morph::Grammeme::ProperName)
                })
    })
}

fn subject_candidate_is_final_member_of_nominal_list(
    tokens: &[Token<'_>],
    subject_index: usize,
    predicate_index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let subject_analyses = analyses_for_token(subject_index);
    let predicate_analyses = analyses_for_token(predicate_index);
    if subject_analyses.is_empty()
        || !subject_analyses
            .iter()
            .all(|analysis| analysis.features.number == Some(crate::morph::Number::Singular))
        || predicate_analyses.is_empty()
        || !predicate_analyses
            .iter()
            .all(|analysis| analysis.features.number == Some(crate::morph::Number::Plural))
    {
        return false;
    }

    let mut phrase_start = subject_index;
    while let Some(previous_index) = previous_non_space_token(tokens, phrase_start) {
        let previous = &tokens[previous_index];
        if previous.kind != TokenKind::Word {
            break;
        }
        let modifier_analyses = analyses_for_token(previous_index);
        let proves_modifier = !modifier_analyses.is_empty()
            && modifier_analyses.iter().all(|analysis| {
                matches!(
                    analysis.pos,
                    crate::morph::PartOfSpeech::Adjective
                        | crate::morph::PartOfSpeech::Participle
                )
            })
            && modifier_analyses.iter().any(|modifier| {
                subject_analyses.iter().any(|subject| {
                    crate::morph::adj_noun_agreement_check(modifier, subject).compatibility
                        == crate::morph::MorphCompatibility::Compatible
                })
            });
        if !proves_modifier {
            break;
        }
        phrase_start = previous_index;
    }

    let Some(final_comma) = previous_non_space_token(tokens, phrase_start).filter(|index| {
        tokens[*index].kind == TokenKind::Punctuation && tokens[*index].text == ","
    }) else {
        return false;
    };
    let Some(previous_comma) = previous_list_comma(tokens, final_comma) else {
        return false;
    };
    let earlier_segment_start = previous_list_segment_start(tokens, previous_comma);
    nominal_list_segment_is_predicateless(
        tokens,
        analyses_for_token,
        earlier_segment_start,
        previous_comma,
    ) && nominal_list_segment_is_predicateless(
        tokens,
        analyses_for_token,
        previous_comma + 1,
        final_comma,
    )
}

fn previous_list_comma(tokens: &[Token<'_>], before: usize) -> Option<usize> {
    for index in (0..before).rev() {
        let token = &tokens[index];
        if token.kind != TokenKind::Punctuation {
            continue;
        }
        if token.text == "," {
            return Some(index);
        }
        if token
            .text
            .chars()
            .any(|ch| matches!(ch, '.' | '!' | '?' | ':' | ';' | '—'))
        {
            return None;
        }
    }
    None
}

fn previous_list_segment_start(tokens: &[Token<'_>], before: usize) -> usize {
    for index in (0..before).rev() {
        let token = &tokens[index];
        if token.kind != TokenKind::Punctuation {
            continue;
        }
        if token.text == ","
            || token
                .text
                .chars()
                .any(|ch| matches!(ch, '.' | '!' | '?' | ':' | ';' | '—'))
        {
            return index + 1;
        }
    }
    0
}

fn nominal_list_segment_is_predicateless(
    tokens: &[Token<'_>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
    start: usize,
    end: usize,
) -> bool {
    let mut has_subject = false;
    for (index, token) in tokens.iter().enumerate().take(end).skip(start) {
        if token.kind != TokenKind::Word {
            continue;
        }
        let analyses = analyses_for_token(index);
        if analyses.iter().any(is_predicate_analysis) {
            return false;
        }
        has_subject |= analyses_prove_direct_nominal_list_member(&analyses);
    }
    has_subject
}

fn analyses_prove_direct_nominal_list_member(
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    !analyses.is_empty()
        && analyses.iter().any(is_subject_analysis)
        && analyses.iter().all(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Noun | crate::morph::PartOfSpeech::Pronoun
            ) && matches!(
                analysis.features.case,
                None | Some(
                    crate::morph::Case::Nominative | crate::morph::Case::Accusative
                )
            )
        })
}

fn is_predicate_analysis(analysis: &crate::morph::MorphAnalysis) -> bool {
    analysis.supports_subject_predicate_agreement()
}
fn is_subject_analysis(analysis: &crate::morph::MorphAnalysis) -> bool {
    matches!(analysis.pos, crate::morph::PartOfSpeech::Noun | crate::morph::PartOfSpeech::Pronoun)
        && !matches!(analysis.features.case, Some(case) if case != crate::morph::Case::Nominative)
}

fn ambiguity_for_term_is_safe(
    ambiguity: &AmbiguityModel<'_>,
    token_index: crate::analysis::TokenIndex,
) -> bool {
    ambiguity
        .for_token_index(token_index)
        .is_some_and(TokenAmbiguity::is_safe_for_confident_diagnostic)
}
