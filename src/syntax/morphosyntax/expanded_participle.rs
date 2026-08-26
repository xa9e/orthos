fn expanded_prepositive_participle_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut out = Vec::new();
    for participle_index in 0..tokens.len() {
        if tokens[participle_index].kind != TokenKind::Word {
            continue;
        }
        let participle_analyses =
            project_full_participle_analyses(analyses_for_token(participle_index));
        if participle_analyses.is_empty() {
            continue;
        }
        let Some((head_index, head_analyses)) = resolve_expanded_prepositive_participle_head(
            tokens,
            participle_index,
            &participle_analyses,
            analyses_for_token,
        ) else {
            continue;
        };
        let constraint = MorphosyntacticConstraint::Agreement(agreement_check_for_analyses(
            crate::morph::AgreementRelationKind::AdjectiveNoun,
            &participle_analyses,
            &head_analyses,
        ));
        out.push(morphosyntactic_relation(
            MorphosyntacticRelationKind::AttributiveAgreement,
            MorphosyntacticRole::Modifier,
            participle_index,
            tokens[participle_index].clone(),
            participle_analyses,
            MorphosyntacticRole::Head,
            head_index,
            tokens[head_index].clone(),
            head_analyses,
            Span::new(tokens[participle_index].span.start, tokens[head_index].span.end),
            SyntaxConfidence::Strong,
            Vec::new(),
            constraint,
        ));
    }
    out
}

fn resolve_expanded_prepositive_participle_head(
    tokens: &[Token<'_>],
    participle_index: usize,
    participles: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Option<(usize, Vec<crate::morph::MorphAnalysis>)> {
    const MAX_WORDS_AFTER_PARTICIPLE: usize = 6;

    let mut word_count = 0usize;
    let mut candidates = Vec::new();
    let passive = participles
        .iter()
        .any(|analysis| analysis.features.voice == Some(crate::morph::Voice::Passive));

    for index in participle_index + 1..tokens.len() {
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
            break;
        }

        word_count += 1;
        if word_count > MAX_WORDS_AFTER_PARTICIPLE {
            break;
        }
        if is_coordination_conjunction(token.text) {
            break;
        }

        let analyses = analyses_for_token(index);
        if analyses.is_empty() {
            if unknown_ascii_word_is_preposition_dependent(tokens, index, analyses_for_token) {
                continue;
            }
            return None;
        }
        if analyses.iter().any(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Verb
                    | crate::morph::PartOfSpeech::Gerund
                    | crate::morph::PartOfSpeech::Predicative
                    | crate::morph::PartOfSpeech::Conjunction
                    | crate::morph::PartOfSpeech::Numeral
            )
        }) {
            break;
        }
        if analyses
            .iter()
            .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Participle)
        {
            return None;
        }

        let head_analyses = project_proven_attributive_head_analyses(token, analyses);
        if head_analyses.is_empty() {
            continue;
        }
        if expanded_noun_is_preposition_governed(tokens, index, analyses_for_token) {
            continue;
        }

        candidates.push((index, word_count, head_analyses));
    }

    if candidates.is_empty() {
        return None;
    }

    // A passive participle commonly governs an instrumental agent before its head:
    // `созданный системой файл`. When a later noun exists, treat a wholly
    // instrumental earlier noun as a dependent, not as a competing head.
    if passive && candidates.len() > 1 {
        let last = candidates.len() - 1;
        candidates = candidates
            .into_iter()
            .enumerate()
            .filter_map(|(position, candidate)| {
                if position < last && noun_analyses_are_only_instrumental(&candidate.2) {
                    None
                } else {
                    Some(candidate)
                }
            })
            .collect();
    }
    let (head_index, head_word_count, head_analyses) = candidates.first()?.clone();
    if head_word_count == 1 {
        // Adjacent prepositive participles are already owned by
        // nominal_group_modifier_agreement_basic. Avoid duplicate diagnostics.
        return None;
    }
    let head_score = participle_head_attachment_score(participles, &head_analyses);
    if head_score == 0 {
        return None;
    }
    if candidates.iter().skip(1).any(|(_, _, later)| {
        participle_head_attachment_score(participles, later) >= head_score
    }) {
        return None;
    }
    Some((head_index, head_analyses))
}

fn participle_head_attachment_score(
    participles: &[crate::morph::MorphAnalysis],
    heads: &[crate::morph::MorphAnalysis],
) -> u8 {
    participles
        .iter()
        .flat_map(|participle| {
            heads.iter().map(move |head| {
                let mut score = 0u8;
                if participle.features.case.is_some()
                    && participle.features.case == head.features.case
                {
                    score += 1;
                }
                if participle.features.number.is_some()
                    && participle.features.number == head.features.number
                {
                    score += 1;
                }
                if participle.features.number == Some(crate::morph::Number::Singular)
                    && head.features.number == Some(crate::morph::Number::Singular)
                    && participle.features.gender.is_some()
                    && participle.features.gender == head.features.gender
                {
                    score += 1;
                }
                score
            })
        })
        .max()
        .unwrap_or(0)
}

fn noun_analyses_are_only_instrumental(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Noun
                && analysis.features.case == Some(crate::morph::Case::Instrumental)
        })
}

fn expanded_noun_is_preposition_governed(
    tokens: &[Token<'_>],
    noun_index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let mut modifiers = 0usize;
    for index in (0..noun_index).rev() {
        let token = &tokens[index];
        if token.kind == TokenKind::Whitespace {
            if token.text.contains(['\n', '\r']) {
                return false;
            }
            continue;
        }
        if token.kind != TokenKind::Word {
            return false;
        }
        if crate::morph::is_known_russian_preposition(token.text)
            || analyses_for_token(index)
                .iter()
                .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Preposition)
        {
            return true;
        }
        let analyses = analyses_for_token(index);
        if modifiers < 2
            && !analyses.is_empty()
            && analyses.iter().all(|analysis| {
                analysis.pos.can_modify_noun()
                    && analysis.features.adjective_form
                        != Some(crate::morph::AdjectiveForm::Short)
            })
        {
            modifiers += 1;
            continue;
        }
        return false;
    }
    false
}

fn unknown_ascii_word_is_preposition_dependent(
    tokens: &[Token<'_>],
    index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    if !tokens[index].text.chars().any(|ch| ch.is_ascii_alphabetic()) {
        return false;
    }
    previous_non_whitespace_index(tokens, index).is_some_and(|previous| {
        tokens[previous].kind == TokenKind::Word
            && (crate::morph::is_known_russian_preposition(tokens[previous].text)
                || analyses_for_token(previous)
                    .iter()
                    .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Preposition))
    })
}
