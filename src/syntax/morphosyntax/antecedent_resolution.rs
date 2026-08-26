fn reliable_noun_analyses(
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    analyses
        .into_iter()
        .filter(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
        .collect()
}

fn nominal_candidates_before<'a>(
    tokens: &[Token<'a>],
    before: usize,
    max_words: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<(usize, Vec<crate::morph::MorphAnalysis>)> {
    let mut out = Vec::new();
    let mut words = 0usize;
    for index in (0..before).rev() {
        let token = &tokens[index];
        if token.kind == TokenKind::Whitespace {
            if token.text.contains(['\n', '\r']) {
                break;
            }
            continue;
        }
        if token.kind == TokenKind::Punctuation {
            break;
        }
        if token.kind != TokenKind::Word {
            continue;
        }
        words += 1;
        if words > max_words {
            break;
        }
        if matches!(
            lower_ru(token.text).as_str(),
            "и" | "а" | "но" | "или" | "либо" | "зато" | "однако"
        ) {
            break;
        }
        if crate::morph::is_known_russian_preposition(token.text) {
            continue;
        }
        let analyses = reliable_noun_analyses(analyses_for_token(index));
        if !analyses.is_empty() {
            out.push((index, analyses));
        }
    }
    out
}

fn modifier_head_pair_score(
    modifier: &crate::morph::MorphAnalysis,
    head: &crate::morph::MorphAnalysis,
) -> u8 {
    if modifier.features.case.is_none() || modifier.features.case != head.features.case {
        return 0;
    }
    let mut score = 1u8;
    if modifier.features.number.is_some()
        && modifier.features.number == head.features.number
    {
        score += 1;
        if modifier.features.number == Some(crate::morph::Number::Singular)
            && modifier.features.gender.is_some()
            && modifier.features.gender == head.features.gender
        {
            score += 1;
        }
    }
    score
}

pub(crate) fn resolve_participle_head_before<'a>(
    tokens: &[Token<'a>],
    before: usize,
    participles: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Option<(usize, Vec<crate::morph::MorphAnalysis>)> {
    let candidates = nominal_candidates_before(tokens, before, 6, analyses_for_token);
    let fallback = if candidates.len() == 1
        && !nominal_region_has_unknown_ascii_word(tokens, before, 6, analyses_for_token)
        && !noun_is_preposition_governed(
            tokens,
            candidates[0].0,
            analyses_for_token,
        )
    {
        Some(candidates[0].clone())
    } else {
        None
    };
    let mut ranked = candidates
        .into_iter()
        .map(|(index, analyses)| {
            let score = participles
                .iter()
                .flat_map(|participle| {
                    analyses
                        .iter()
                        .map(move |head| modifier_head_pair_score(participle, head))
                })
                .max()
                .unwrap_or(0);
            (score, index, analyses)
        })
        .filter(|(score, _, _)| *score >= 1)
        .collect::<Vec<_>>();
    ranked.sort_by_key(|(score, index, _)| (std::cmp::Reverse(*score), std::cmp::Reverse(*index)));
    let Some(best) = ranked.first() else {
        return fallback;
    };
    if ranked.get(1).is_some_and(|next| next.0 == best.0) {
        return None;
    }
    Some((best.1, best.2.clone()))
}

fn noun_is_preposition_governed(
    tokens: &[Token<'_>],
    noun_index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    previous_non_whitespace_index(tokens, noun_index).is_some_and(|index| {
        tokens[index].kind == TokenKind::Word
            && (crate::morph::is_known_russian_preposition(tokens[index].text)
                || analyses_for_token(index)
                    .iter()
                    .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Preposition))
    })
}

fn nominal_region_has_unknown_ascii_word(
    tokens: &[Token<'_>],
    before: usize,
    max_words: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let mut words = 0usize;
    for index in (0..before).rev() {
        let token = &tokens[index];
        if token.kind == TokenKind::Whitespace {
            if token.text.contains(['\n', '\r']) {
                break;
            }
            continue;
        }
        if token.kind == TokenKind::Punctuation {
            break;
        }
        if token.kind != TokenKind::Word {
            continue;
        }
        words += 1;
        if words > max_words {
            break;
        }
        if token.text.chars().any(|ch| ch.is_ascii_alphabetic())
            && analyses_for_token(index).is_empty()
        {
            return true;
        }
    }
    false
}

fn relative_candidate_is_feature_compatible(
    noun: &[crate::morph::MorphAnalysis],
    relative: &[crate::morph::MorphAnalysis],
) -> bool {
    noun.iter().any(|head| {
        relative.iter().any(|pronoun| {
            let number_matches = head.features.number.is_some()
                && head.features.number == pronoun.features.number;
            if !number_matches {
                return false;
            }
            if head.features.number == Some(crate::morph::Number::Plural) {
                return true;
            }
            head.features.gender.is_some() && head.features.gender == pronoun.features.gender
        })
    })
}

fn relative_head_boundary_is_safe(
    tokens: &[Token<'_>],
    before: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let Some(nearest) = previous_non_whitespace_index(tokens, before) else {
        return false;
    };
    if tokens[nearest].kind != TokenKind::Word {
        return false;
    }
    let analyses = analyses_for_token(nearest);
    analyses.iter().any(|analysis| {
        analysis.pos == crate::morph::PartOfSpeech::Noun || analysis.pos.can_modify_noun()
    })
}

fn resolve_relative_head_before<'a>(
    tokens: &[Token<'a>],
    before: usize,
    relative: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Option<(usize, Vec<crate::morph::MorphAnalysis>)> {
    if !relative_head_boundary_is_safe(tokens, before, analyses_for_token) {
        return None;
    }
    let candidates = nominal_candidates_before(tokens, before, 6, analyses_for_token);
    if candidates.len() == 1 {
        return candidates.into_iter().next();
    }
    let mut compatible = candidates
        .into_iter()
        .filter(|(_, analyses)| relative_candidate_is_feature_compatible(analyses, relative))
        .collect::<Vec<_>>();
    (compatible.len() == 1).then(|| compatible.pop().unwrap())
}

pub(crate) fn resolve_fronted_relative_antecedent_before<'a>(
    tokens: &[Token<'a>],
    before: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Option<(usize, Vec<crate::morph::MorphAnalysis>)> {
    if !relative_head_boundary_is_safe(tokens, before, analyses_for_token) {
        return None;
    }
    let mut candidates = nominal_candidates_before(tokens, before, 6, analyses_for_token);
    (candidates.len() == 1).then(|| candidates.pop().unwrap())
}

fn recent_comma_before(tokens: &[Token<'_>], before: usize, max_words: usize) -> Option<usize> {
    let mut words = 0usize;
    for index in (0..before).rev() {
        let token = &tokens[index];
        if token.kind == TokenKind::Whitespace {
            if token.text.contains(['\n', '\r']) {
                return None;
            }
            continue;
        }
        if token.kind == TokenKind::Punctuation {
            return (token.text == ",").then_some(index);
        }
        if token.kind == TokenKind::Word {
            words += 1;
            if words > max_words {
                return None;
            }
        }
    }
    None
}
