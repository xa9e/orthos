#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ClauseTermRole {
    SubjectCandidate,
    Predicate,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ClauseTerm<'a> {
    pub token_index: crate::analysis::TokenIndex,
    pub token: Token<'a>,
    pub role: ClauseTermRole,
    pub analyses: Vec<crate::morph::MorphAnalysis>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ClauseCandidate<'a> {
    pub id: usize,
    pub span: Span,
    pub token_range: crate::analysis::TokenRange,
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
        token_range: island.token_range,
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
            let analyses = crate::morph::prefer_project_analyses(
                ambiguity
                    .analyses_for_token(crate::analysis::TokenIndex::new(idx))
                    .to_vec(),
            );
            analyses_prove_predicate(&analyses).then(|| ClauseTerm {
                token_index: crate::analysis::TokenIndex::new(idx),
                token: tokens[idx].clone(),
                role: ClauseTermRole::Predicate,
                analyses,
            })
        })
}

fn find_subject_before_predicate<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    island: &SyntacticIsland,
    predicate_index: crate::analysis::TokenIndex,
) -> Option<ClauseTerm<'a>> {
    island_token_indices(island)
        .into_iter()
        .filter(|idx| *idx < predicate_index.get())
        .rev()
        .find_map(|idx| {
            let token = tokens.get(idx)?;
            if token.kind != TokenKind::Word {
                return None;
            }
            let analyses = crate::morph::prefer_project_analyses(
                ambiguity
                    .analyses_for_token(crate::analysis::TokenIndex::new(idx))
                    .to_vec(),
            );
            (analyses_prove_subject(&analyses)
                && clause_subject_context_is_safe(
                    tokens,
                    ambiguity,
                    idx,
                    predicate_index.get(),
                ))
                .then(|| ClauseTerm {
                token_index: crate::analysis::TokenIndex::new(idx),
                token: token.clone(),
                role: ClauseTermRole::SubjectCandidate,
                analyses,
            })
        })
}

fn island_token_indices(island: &SyntacticIsland) -> Vec<usize> {
    (island.token_range.start().get()..=island.token_range.end().get()).collect()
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
