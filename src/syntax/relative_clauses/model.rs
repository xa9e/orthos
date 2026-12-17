#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum RelativePronounClauseRole {
    Subject,
    DirectObject,
    GovernedObject(crate::morph::Case),
    PrepositionalObject(crate::morph::Case),
    Unresolved,
}

impl RelativePronounClauseRole {
    pub fn expected_case(self) -> Option<crate::morph::Case> {
        match self {
            Self::Subject => Some(crate::morph::Case::Nominative),
            Self::DirectObject => Some(crate::morph::Case::Accusative),
            Self::GovernedObject(case) | Self::PrepositionalObject(case) => Some(case),
            Self::Unresolved => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Subject => "subject",
            Self::DirectObject => "direct_object",
            Self::GovernedObject(_) => "governed_object",
            Self::PrepositionalObject(_) => "prepositional_object",
            Self::Unresolved => "unresolved",
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RelativeClauseCandidate<'a> {
    pub antecedent: MorphosyntacticTerm<'a>,
    pub relative_pronoun: MorphosyntacticTerm<'a>,
    pub predicate: MorphosyntacticTerm<'a>,
    pub relative_role: RelativePronounClauseRole,
    pub main_predicate: Option<MorphosyntacticTerm<'a>>,
    pub span: Span,
    pub closing_gap: Option<Span>,
    pub explicit_closing_comma: bool,
    pub confidence: SyntaxConfidence,
    pub blockers: Vec<SuppressionReason>,
}

impl<'a> RelativeClauseCandidate<'a> {
    pub fn is_actionable(&self) -> bool {
        self.confidence.is_actionable() && self.blockers.is_empty()
    }

    pub fn inferred_main_predicate_index(&self) -> Option<crate::analysis::TokenIndex> {
        self.main_predicate.as_ref().map(|term| term.token_index)
    }

    pub fn token_is_inside_body(&self, token_index: crate::analysis::TokenIndex) -> bool {
        let index = token_index.get();
        self.relative_pronoun.token_index.get() <= index
            && self
                .main_predicate
                .as_ref()
                .is_none_or(|main| index < main.token_index.get())
    }
}

pub fn relative_clause_candidates_from_facts<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    morphosyntax: &MorphosyntaxDocument<'a>,
    clause_boundaries: &ClauseBoundaryMap,
) -> Vec<RelativeClauseCandidate<'a>> {
    morphosyntax
        .relations_by_kind(MorphosyntacticRelationKind::RelativePronounAntecedentAgreement)
        .filter_map(|relation| {
            relative_clause_candidate(tokens, ambiguity, relation, clause_boundaries)
        })
        .collect()
}

fn relative_clause_candidate<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    relation: &MorphosyntacticRelation<'a>,
    clause_boundaries: &ClauseBoundaryMap,
) -> Option<RelativeClauseCandidate<'a>> {
    let relative_index = relation.dependent.token_index.get();
    let (predicate_index, predicate_analyses) =
        next_proven_predicate(tokens, ambiguity, relative_index, 10)?;
    let role_predicate_analyses =
        ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(predicate_index));
    let relative_role = infer_relative_pronoun_clause_role(
        tokens,
        ambiguity,
        relative_index,
        predicate_index,
        role_predicate_analyses,
    );
    let predicate = MorphosyntacticTerm {
        token_index: crate::analysis::TokenIndex::new(predicate_index),
        token: tokens[predicate_index].clone(),
        role: MorphosyntacticRole::Predicate,
        analyses: predicate_analyses,
    };
    let main = inferred_relative_clause_main_predicate(
        tokens,
        ambiguity,
        relation,
        &predicate,
        clause_boundaries,
    );
    let (main_predicate, closing_gap, explicit_closing_comma, end) =
        if let Some(main) = main {
            let main_index = main.token_index.get();
            let previous = previous_non_whitespace_index(tokens, main_index)?;
            let has_comma = tokens[predicate_index + 1..main_index]
                .iter()
                .any(|token| token.kind == TokenKind::Punctuation && token.text == ",");
            let gap = (!has_comma && tokens[previous].span.end < tokens[main_index].span.start)
                .then(|| Span::new(tokens[previous].span.end, tokens[main_index].span.start));
            (Some(main), gap, has_comma, tokens[previous].span.end)
        } else {
            (None, None, false, predicate.token.span.end)
        };

    Some(RelativeClauseCandidate {
        antecedent: relation.governor.clone(),
        relative_pronoun: relation.dependent.clone(),
        predicate,
        relative_role,
        main_predicate,
        span: Span::new(relation.dependent.token.span.start, end),
        closing_gap,
        explicit_closing_comma,
        confidence: relation.confidence,
        blockers: relation.blockers.iter().copied().map(SuppressionReason::from).collect(),
    })
}

fn inferred_relative_clause_main_predicate<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    relation: &MorphosyntacticRelation<'a>,
    relative_predicate: &MorphosyntacticTerm<'a>,
    clause_boundaries: &ClauseBoundaryMap,
) -> Option<MorphosyntacticTerm<'a>> {
    let mut words = 0usize;
    for index in relative_predicate.token_index.get() + 1..tokens.len() {
        let token = &tokens[index];
        if token.kind == TokenKind::Punctuation
            && token.text.chars().any(|ch| matches!(ch, ';' | ':' | '.' | '!' | '?' | '—'))
        {
            break;
        }
        if token.kind != TokenKind::Word {
            continue;
        }
        words += 1;
        if words > 14 {
            break;
        }
        let analyses = crate::morph::prefer_project_analyses(
            ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(index))
                .to_vec(),
        );
        if !analyses_prove_predicate(&analyses)
            || !antecedent_can_govern_main_predicate(&relation.governor.analyses, &analyses)
            || clause_boundaries
                .blockers_between_tokens(relation.dependent.token_index.get(), index)
                .contains(&SuppressionReason::ClauseBoundary)
            || predicate_is_coordinated_with_previous(tokens, index)
            || predicate_belongs_to_followup_relative_branch(
                tokens,
                ambiguity,
                relative_predicate.token_index.get(),
                index,
            )
            || explicit_local_subject_supports_predicate(
                tokens,
                ambiguity,
                relative_predicate,
                index,
                &analyses,
            )
        {
            continue;
        }
        return Some(MorphosyntacticTerm {
            token_index: crate::analysis::TokenIndex::new(index),
            token: token.clone(),
            role: MorphosyntacticRole::Predicate,
            analyses,
        });
    }
    None
}

fn next_proven_predicate(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    from: usize,
    max_words: usize,
) -> Option<(usize, Vec<crate::morph::MorphAnalysis>)> {
    let mut words = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(from + 1) {
        if token.kind == TokenKind::Punctuation
            && token.text.chars().any(|ch| matches!(ch, ';' | ':' | '.' | '!' | '?' | '—'))
        {
            break;
        }
        if token.kind != TokenKind::Word {
            continue;
        }
        words += 1;
        if words > max_words {
            break;
        }
        let analyses = crate::morph::prefer_project_analyses(
            ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(index))
                .to_vec(),
        );
        if analyses_prove_predicate(&analyses) {
            return Some((index, analyses));
        }
    }
    None
}

fn antecedent_can_govern_main_predicate(
    antecedent: &[crate::morph::MorphAnalysis],
    predicate: &[crate::morph::MorphAnalysis],
) -> bool {
    if antecedent.is_empty()
        || antecedent
            .iter()
            .any(|analysis| analysis.pos != crate::morph::PartOfSpeech::Noun)
    {
        return false;
    }
    let nominative = antecedent
        .iter()
        .filter(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative))
        .cloned()
        .collect::<Vec<_>>();
    if nominative.is_empty() {
        return false;
    }
    crate::morph::subject_predicate_feature_unification(&nominative, predicate)
        .compatibility()
        == crate::morph::MorphCompatibility::Compatible
        || (nominative.iter().all(crate::morph::is_common_gender_person)
            && common_person_predicate_gender(predicate).is_some())
}

fn predicate_is_coordinated_with_previous(tokens: &[Token<'_>], predicate_index: usize) -> bool {
    previous_non_whitespace_index(tokens, predicate_index).is_some_and(|index| {
        tokens[index].kind == TokenKind::Word
            && matches!(lower_ru(tokens[index].text).as_str(), "и" | "или" | "либо" | "да")
    })
}

fn explicit_local_subject_supports_predicate(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    relative_predicate: &MorphosyntacticTerm<'_>,
    main_predicate_index: usize,
    main_predicate_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    let Some(candidate_index) = previous_non_whitespace_index(tokens, main_predicate_index) else {
        return false;
    };
    if candidate_index <= relative_predicate.token_index.get()
        || tokens[candidate_index].kind != TokenKind::Word
    {
        return false;
    }
    let candidate = crate::morph::prefer_project_analyses(
        ambiguity
            .analyses_for_token(crate::analysis::TokenIndex::new(candidate_index))
            .to_vec(),
    );
    crate::morph::subject_predicate_feature_unification(&candidate, main_predicate_analyses)
        .compatibility()
        == crate::morph::MorphCompatibility::Compatible
}
