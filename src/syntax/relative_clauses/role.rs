fn infer_relative_pronoun_clause_role(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    relative_index: usize,
    predicate_index: usize,
    predicate_analyses: &[crate::morph::MorphAnalysis],
) -> RelativePronounClauseRole {
    if relative_clause_pronoun_is_preposition_governed(tokens, ambiguity, relative_index) {
        return relative_prepositional_object_case(
            tokens,
            ambiguity,
            relative_index,
            predicate_analyses,
        )
        .map(RelativePronounClauseRole::PrepositionalObject)
        .unwrap_or(RelativePronounClauseRole::Unresolved);
    }
    let has_explicit_subject = relative_clause_has_explicit_subject(
        tokens,
        ambiguity,
        relative_index,
        predicate_index,
        predicate_analyses,
    );
    let bare_case = relative_bare_governed_object_case(predicate_analyses)
        .filter(|case| *case != crate::morph::Case::Accusative);
    let observed_cases = ambiguity
        .analyses_for_token(crate::analysis::TokenIndex::new(relative_index))
        .iter()
        .filter(|analysis| is_relative_pronoun_reading(analysis))
        .filter_map(|analysis| analysis.features.case)
        .collect::<BTreeSet<_>>();

    if has_explicit_subject && let Some(case) = bare_case {
        return RelativePronounClauseRole::GovernedObject(case);
    }
    if !has_explicit_subject && relative_predicate_has_reviewed_non_accusative_object(predicate_analyses) {
        if let Some(case) = bare_case
            && observed_cases.contains(&case)
            && !observed_cases.contains(&crate::morph::Case::Nominative)
        {
            return RelativePronounClauseRole::GovernedObject(case);
        }
        if !observed_cases.contains(&crate::morph::Case::Nominative) {
            return RelativePronounClauseRole::Unresolved;
        }
    }
    if adjacent_word_index(tokens, relative_index) == Some(predicate_index)
        && relative_subject_predicate_is_reliable(predicate_analyses)
        && !has_explicit_subject
    {
        return RelativePronounClauseRole::Subject;
    }
    if relative_predicate_is_reliable_transitive(predicate_analyses) && has_explicit_subject {
        return RelativePronounClauseRole::DirectObject;
    }
    RelativePronounClauseRole::Unresolved
}


fn relative_predicate_has_reviewed_non_accusative_object(
    predicate_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    predicate_analyses.iter().any(|analysis| {
        analysis.pos == crate::morph::PartOfSpeech::Verb
            && SYNTAX_VERB_GOVERNMENT
                .direct_entries_for_lemma(&analysis.lemma)
                .into_iter()
                .any(|entry| {
                    entry
                        .allowed_cases
                        .iter()
                        .any(|case| *case != crate::morph::Case::Accusative)
                })
    })
}

fn relative_bare_governed_object_case(
    predicate_analyses: &[crate::morph::MorphAnalysis],
) -> Option<crate::morph::Case> {
    let lemmas = predicate_analyses
        .iter()
        .filter(|analysis| analysis.pos == crate::morph::PartOfSpeech::Verb)
        .map(|analysis| lower_ru(&analysis.lemma))
        .collect::<BTreeSet<_>>();
    if lemmas.is_empty() {
        return None;
    }
    let mut cases = BTreeSet::new();
    for lemma in lemmas {
        let entries = SYNTAX_VERB_GOVERNMENT.direct_entries_for_lemma(&lemma);
        if entries.is_empty() {
            return None;
        }
        for entry in entries {
            cases.extend(entry.allowed_cases.iter().copied());
        }
    }
    (cases.len() == 1).then(|| *cases.iter().next().unwrap())
}

fn relative_prepositional_object_case(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    relative_index: usize,
    predicate_analyses: &[crate::morph::MorphAnalysis],
) -> Option<crate::morph::Case> {
    let preposition_index = previous_non_whitespace_index(tokens, relative_index)?;
    if tokens[preposition_index].kind != TokenKind::Word {
        return None;
    }
    let preposition_is_known = crate::morph::is_known_russian_preposition(tokens[preposition_index].text)
        || ambiguity
            .analyses_for_token(crate::analysis::TokenIndex::new(preposition_index))
            .iter()
            .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Preposition);
    if !preposition_is_known {
        return None;
    }
    let preposition = lower_ru(tokens[preposition_index].text);
    let lemmas = predicate_analyses
        .iter()
        .filter(|analysis| analysis.pos == crate::morph::PartOfSpeech::Verb)
        .map(|analysis| lower_ru(&analysis.lemma))
        .collect::<BTreeSet<_>>();
    if lemmas.is_empty() {
        return None;
    }
    let mut cases = BTreeSet::new();
    for lemma in lemmas {
        let entries = SYNTAX_VERB_GOVERNMENT
            .prepositional_entries_for_lemma(&lemma)
            .into_iter()
            .filter(|entry| entry.preposition.as_deref() == Some(preposition.as_str()))
            .collect::<Vec<_>>();
        if entries.is_empty() {
            return None;
        }
        for entry in entries {
            cases.extend(entry.allowed_cases.iter().copied());
        }
    }
    (cases.len() == 1).then(|| *cases.iter().next().unwrap())
}

fn relative_clause_pronoun_is_preposition_governed(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    relative_index: usize,
) -> bool {
    previous_non_whitespace_index(tokens, relative_index).is_some_and(|index| {
        tokens[index].kind == TokenKind::Word
            && (crate::morph::is_known_russian_preposition(tokens[index].text)
                || ambiguity
                    .analyses_for_token(crate::analysis::TokenIndex::new(index))
                    .iter()
                    .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Preposition))
    })
}

pub(crate) fn relative_pronoun_unique_preposition_government_case(
    tokens: &[Token<'_>],
    relative_index: usize,
) -> Option<(crate::morph::Case, Span, String)> {
    let preposition_index = previous_non_whitespace_index(tokens, relative_index)?;
    let preposition_token = tokens.get(preposition_index)?;
    if preposition_token.kind != TokenKind::Word {
        return None;
    }
    let entries = SYNTAX_PREPOSITION_GOVERNMENT.lookup(preposition_token.text);
    if entries.is_empty() {
        return None;
    }
    let cases = entries
        .iter()
        .flat_map(|entry| entry.allowed_cases.iter().copied())
        .collect::<BTreeSet<_>>();
    if cases.len() != 1 {
        return None;
    }
    Some((
        *cases.iter().next().unwrap(),
        preposition_token.span,
        lower_ru(preposition_token.text),
    ))
}

fn relative_clause_has_explicit_subject(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    relative_index: usize,
    predicate_index: usize,
    predicate_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    let end = (predicate_index + 6).min(tokens.len());
    for index in relative_index + 1..end {
        if index == predicate_index || tokens[index].kind != TokenKind::Word {
            continue;
        }
        if index > predicate_index
            && tokens[predicate_index + 1..index].iter().any(|token| {
                token.kind == TokenKind::Punctuation
                    && token
                        .text
                        .chars()
                        .any(|ch| matches!(ch, ',' | ';' | ':' | '.' | '!' | '?' | '—'))
            })
        {
            break;
        }
        let subject = ambiguity
            .analyses_for_token(crate::analysis::TokenIndex::new(index))
            .iter()
            .filter(|analysis| {
                matches!(
                    analysis.pos,
                    crate::morph::PartOfSpeech::Noun
                        | crate::morph::PartOfSpeech::Pronoun
                        | crate::morph::PartOfSpeech::Numeral
                ) && analysis.features.case == Some(crate::morph::Case::Nominative)
            })
            .cloned()
            .collect::<Vec<_>>();
        if !subject.is_empty()
            && crate::morph::subject_predicate_feature_unification(
                &subject,
                predicate_analyses,
            )
            .compatibility()
                == crate::morph::MorphCompatibility::Compatible
        {
            return true;
        }
    }
    false
}

