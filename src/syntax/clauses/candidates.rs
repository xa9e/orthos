#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ClauseTermRole {
    SubjectCandidate,
    Predicate,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ClauseTerm<'a> {
    pub token_index: usize,
    pub token: Token<'a>,
    pub role: ClauseTermRole,
    pub analyses: Vec<crate::morph::MorphAnalysis>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ClauseCandidate<'a> {
    pub id: usize,
    pub span: Span,
    pub start_token: Option<usize>,
    pub end_token: Option<usize>,
    pub island_id: Option<usize>,
    pub predicate: Option<ClauseTerm<'a>>,
    pub subject_candidate: Option<ClauseTerm<'a>>,
    pub confidence: SyntaxConfidence,
    pub blockers: Vec<SuppressionReason>,
}

impl<'a> ClauseCandidate<'a> {
    pub fn is_actionable(&self) -> bool {
        self.confidence.is_actionable() && self.blockers.is_empty()
    }
}

pub fn clause_candidates_from_islands<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    islands: &SyntacticIslandMap,
) -> Vec<ClauseCandidate<'a>> {
    let mut clauses = Vec::new();
    for island in islands.islands() {
        clauses.push(clause_candidate_for_island(clauses.len(), tokens, ambiguity, island));
    }
    clauses
}

fn clause_candidate_for_island<'a>(
    id: usize,
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    island: &SyntacticIsland,
) -> ClauseCandidate<'a> {
    let predicate = find_predicate(tokens, ambiguity, island);
    let subject_candidate = predicate
        .as_ref()
        .and_then(|predicate| find_subject_before_predicate(tokens, ambiguity, island, predicate.token_index));

    let mut blockers = island.blockers.clone();
    if predicate.is_none() {
        blockers.push(SuppressionReason::ConflictNotProven);
    }
    if subject_candidate.is_none() {
        blockers.push(SuppressionReason::InsufficientMorphology);
    }
    if predicate
        .as_ref()
        .is_some_and(|term| !ambiguity_for_term_is_safe(ambiguity, term.token_index))
    {
        blockers.push(SuppressionReason::AmbiguousMorphology);
    }
    if subject_candidate
        .as_ref()
        .is_some_and(|term| !ambiguity_for_term_is_safe(ambiguity, term.token_index))
    {
        blockers.push(SuppressionReason::AmbiguousMorphology);
    }
    blockers.sort_unstable();
    blockers.dedup();

    ClauseCandidate {
        id,
        span: island.span,
        start_token: island.start_token,
        end_token: island.end_token,
        island_id: Some(island.id),
        predicate,
        subject_candidate,
        confidence: if blockers.is_empty() {
            SyntaxConfidence::Strong
        } else {
            SyntaxConfidence::Weak
        },
        blockers,
    }
}

fn find_predicate<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    island: &SyntacticIsland,
) -> Option<ClauseTerm<'a>> {
    island_token_indices(island)
        .into_iter()
        .filter(|idx| tokens.get(*idx).is_some_and(|token| token.kind == TokenKind::Word))
        .find_map(|idx| {
            let analyses = ambiguity.analyses_for_token(idx);
            analyses_prove_predicate(analyses).then(|| ClauseTerm {
                token_index: idx,
                token: tokens[idx].clone(),
                role: ClauseTermRole::Predicate,
                analyses: analyses.to_vec(),
            })
        })
}

fn find_subject_before_predicate<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    island: &SyntacticIsland,
    predicate_index: usize,
) -> Option<ClauseTerm<'a>> {
    island_token_indices(island)
        .into_iter()
        .filter(|idx| *idx < predicate_index)
        .rev()
        .find_map(|idx| {
            let token = tokens.get(idx)?;
            if token.kind != TokenKind::Word {
                return None;
            }
            let analyses = ambiguity.analyses_for_token(idx);
            (analyses_prove_subject(analyses)
                && clause_subject_context_is_safe(
                    tokens,
                    ambiguity,
                    idx,
                    predicate_index,
                ))
                .then(|| ClauseTerm {
                token_index: idx,
                token: token.clone(),
                role: ClauseTermRole::SubjectCandidate,
                analyses: analyses.to_vec(),
            })
        })
}

fn island_token_indices(island: &SyntacticIsland) -> Vec<usize> {
    match (island.start_token, island.end_token) {
        (Some(start), Some(end)) if start <= end => (start..=end).collect(),
        _ => Vec::new(),
    }
}

fn analyses_prove_predicate(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    !analyses.is_empty()
        && analyses.iter().any(is_predicate_analysis)
        && analyses.iter().all(is_predicate_analysis)
        && analyses.iter().all(|analysis| {
            analysis.features.mood != Some(crate::morph::Mood::Imperative)
        })
}

fn analyses_prove_subject(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    !analyses.is_empty()
        && analyses.iter().any(is_subject_analysis)
        && analyses.iter().all(is_subject_analysis)
}

fn clause_subject_context_is_safe(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    subject_index: usize,
    predicate_index: usize,
) -> bool {
    if subject_candidate_has_competing_nominal_structure(
        tokens,
        subject_index,
        predicate_index,
        ambiguity.analyses_for_token(subject_index),
        &|token_index| ambiguity.analyses_for_token(token_index).to_vec(),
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
                    || ambiguity.analyses_for_token(token_index).iter().any(|analysis| {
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
        .analyses_for_token(subject_index)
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
                .analyses_for_token(previous_word_index)
                .iter()
                .any(|analysis| {
                    analysis
                        .features
                        .grammemes
                        .contains(&crate::morph::Grammeme::ProperName)
                })
    })
}

fn is_predicate_analysis(analysis: &crate::morph::MorphAnalysis) -> bool {
    match analysis.pos {
        crate::morph::PartOfSpeech::Verb => {
            !matches!(analysis.features.verb_form, Some(crate::morph::VerbForm::Infinitive))
        }
        crate::morph::PartOfSpeech::Predicative => true,
        crate::morph::PartOfSpeech::Adjective => {
            matches!(analysis.features.adjective_form, Some(crate::morph::AdjectiveForm::Short))
        }
        crate::morph::PartOfSpeech::Participle => {
            matches!(analysis.features.adjective_form, Some(crate::morph::AdjectiveForm::Short))
                || analysis.features.normalized_tags.contains("prts")
        }
        _ => false,
    }
}

fn is_subject_analysis(analysis: &crate::morph::MorphAnalysis) -> bool {
    matches!(analysis.pos, crate::morph::PartOfSpeech::Noun | crate::morph::PartOfSpeech::Pronoun)
        && !matches!(analysis.features.case, Some(case) if case != crate::morph::Case::Nominative)
}

fn ambiguity_for_term_is_safe(ambiguity: &AmbiguityModel<'_>, token_index: usize) -> bool {
    ambiguity
        .for_token_index(token_index)
        .is_some_and(TokenAmbiguity::is_safe_for_confident_diagnostic)
}
