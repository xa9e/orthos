#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ClauseSubjectPosition {
    Preposed,
    Postposed,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ClausePredicateKind {
    FiniteVerb,
    Predicative,
    ShortAdjective,
    ShortParticiple,
    Nominal,
    Ambiguous,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ClauseCoreSource {
    SubjectPredicateAgreement,
    QuantifiedSubjectPredicateAgreement,
    CoordinatedSubjectPredicateAgreement,
    ZeroCopulaNominal,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ClauseCore<'a> {
    pub id: usize,
    pub island_id: usize,
    pub subject: MorphosyntacticTerm<'a>,
    pub subject_span: Span,
    pub coordination_group_id: Option<usize>,
    pub predicate: MorphosyntacticTerm<'a>,
    pub subject_position: ClauseSubjectPosition,
    pub predicate_kind: ClausePredicateKind,
    pub source: ClauseCoreSource,
    pub span: Span,
    pub confidence: SyntaxConfidence,
    pub blockers: Vec<SyntaxRelationBlocker>,
}

impl<'a> ClauseCore<'a> {
    pub fn is_actionable(&self) -> bool {
        self.confidence.is_actionable()
            && self.blockers.is_empty()
            && self.predicate_kind != ClausePredicateKind::Ambiguous
    }

    pub fn is_finite_verbal(&self) -> bool {
        self.predicate_kind == ClausePredicateKind::FiniteVerb
    }
}


#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum PredicateCoreSource {
    Morphology,
    RecoverableNegatedVerb,
    ZeroCopulaNominal,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PredicateCore<'a> {
    pub id: usize,
    pub island_id: usize,
    pub predicate: ClauseTerm<'a>,
    pub predicate_kind: ClausePredicateKind,
    pub source: PredicateCoreSource,
    pub normalized_surface: Option<String>,
    pub confidence: SyntaxConfidence,
}

impl<'a> PredicateCore<'a> {
    pub fn is_actionable(&self) -> bool {
        self.confidence.is_actionable() && self.predicate_kind != ClausePredicateKind::Ambiguous
    }

    pub fn is_finite_verbal(&self) -> bool {
        self.predicate_kind == ClausePredicateKind::FiniteVerb
    }
}

pub fn predicate_cores_from_facts<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    islands: &SyntacticIslandMap,
    analyses_for_surface: &impl Fn(&str) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<PredicateCore<'a>> {
    let mut out = Vec::new();
    for (token_index, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::Word {
            continue;
        }
        let Some(island) = islands.island_for_token(token_index) else {
            continue;
        };
        if !island.is_actionable() {
            continue;
        }
        let analyses = crate::morph::prefer_project_analyses(
            ambiguity
                .analyses_for_token(crate::analysis::TokenIndex::new(token_index))
                .to_vec(),
        );
        let (analyses, source, normalized_surface) =
            predicate_core_readings(token.text, analyses, analyses_for_surface);
        let predicate_kind = clause_predicate_kind(&analyses);
        if predicate_kind == ClausePredicateKind::Ambiguous {
            continue;
        }
        out.push(PredicateCore {
            id: out.len(),
            island_id: island.id,
            predicate: ClauseTerm {
                token_index: crate::analysis::TokenIndex::new(token_index),
                token: token.clone(),
                role: ClauseTermRole::Predicate,
                analyses,
            },
            predicate_kind,
            source,
            normalized_surface,
            confidence: SyntaxConfidence::Strong.min(island.confidence),
        });
    }
    out
}

fn predicate_core_readings(
    surface: &str,
    analyses: Vec<crate::morph::MorphAnalysis>,
    analyses_for_surface: &impl Fn(&str) -> Vec<crate::morph::MorphAnalysis>,
) -> (
    Vec<crate::morph::MorphAnalysis>,
    PredicateCoreSource,
    Option<String>,
) {
    if !analyses.is_empty() {
        return (analyses, PredicateCoreSource::Morphology, None);
    }
    let Some((suggestion, recovered)) =
        crate::morph::split_negated_verb_candidate_with_analyses(surface, analyses_for_surface)
    else {
        return (analyses, PredicateCoreSource::Morphology, None);
    };
    let recovered = crate::morph::prefer_project_analyses(recovered);
    if clause_predicate_kind(&recovered) != ClausePredicateKind::FiniteVerb {
        return (Vec::new(), PredicateCoreSource::Morphology, None);
    }
    (
        recovered,
        PredicateCoreSource::RecoverableNegatedVerb,
        Some(suggestion.lexical_base),
    )
}

pub fn clause_cores_from_facts<'a>(
    tokens: &[Token<'a>],
    morphosyntax: &MorphosyntaxDocument<'a>,
    zero_copula_nominal_cores: &[ZeroCopulaNominalCore<'a>],
    coordination_groups: &[CoordinationGroup<'a>],
    islands: &SyntacticIslandMap,
) -> Vec<ClauseCore<'a>> {
    let mut candidates = morphosyntax
        .relations()
        .iter()
        .filter_map(|relation| clause_core_from_relation(relation, islands))
        .collect::<Vec<_>>();
    candidates.extend(
        zero_copula_nominal_cores
            .iter()
            .filter(|core| core.is_actionable())
            .map(clause_core_from_zero_copula),
    );
    candidates.extend(coordination_groups.iter().filter_map(|group| {
        clause_core_from_coordinated_subject(group, tokens, morphosyntax, islands)
    }));

    candidates.sort_by_key(|core| {
        (
            core.span.start,
            core.span.end,
            core.predicate.token_index.get(),
            core.subject.token_index.get(),
        )
    });

    let mut selected = Vec::new();
    let mut used_subjects = BTreeSet::new();
    let mut used_predicates = BTreeSet::new();
    for mut core in candidates {
        let subject_index = core.subject.token_index.get();
        let predicate_index = core.predicate.token_index.get();
        let overlaps_selected_subject = selected.iter().any(|selected_core: &ClauseCore<'_>| {
            core.subject_span.start < selected_core.subject_span.end
                && selected_core.subject_span.start < core.subject_span.end
        });
        if used_subjects.contains(&subject_index)
            || overlaps_selected_subject
            || used_predicates.contains(&predicate_index)
        {
            continue;
        }
        used_subjects.insert(subject_index);
        used_predicates.insert(predicate_index);
        core.id = selected.len();
        selected.push(core);
    }
    selected
}

fn clause_core_from_relation<'a>(
    relation: &MorphosyntacticRelation<'a>,
    islands: &SyntacticIslandMap,
) -> Option<ClauseCore<'a>> {
    let source = match relation.kind {
        MorphosyntacticRelationKind::SubjectPredicateAgreement => {
            ClauseCoreSource::SubjectPredicateAgreement
        }
        MorphosyntacticRelationKind::QuantifiedSubjectPredicateAgreement => {
            ClauseCoreSource::QuantifiedSubjectPredicateAgreement
        }
        _ => return None,
    };
    if relation.governor.role != MorphosyntacticRole::Subject
        || relation.dependent.role != MorphosyntacticRole::Predicate
    {
        return None;
    }
    let subject_island = islands.island_for_token(relation.governor.token_index.get())?;
    let predicate_island = islands.island_for_token(relation.dependent.token_index.get())?;
    if subject_island.id != predicate_island.id || !subject_island.is_actionable() {
        return None;
    }

    let subject_position = if relation.governor.token_index < relation.dependent.token_index {
        ClauseSubjectPosition::Preposed
    } else {
        ClauseSubjectPosition::Postposed
    };
    Some(ClauseCore {
        id: 0,
        island_id: subject_island.id,
        subject: relation.governor.clone(),
        subject_span: relation.governor.token.span,
        coordination_group_id: None,
        predicate: relation.dependent.clone(),
        subject_position,
        predicate_kind: clause_predicate_kind(&relation.dependent.analyses),
        source,
        span: relation.span,
        confidence: relation.confidence.min(subject_island.confidence),
        blockers: relation.blockers.clone(),
    })
}

fn clause_core_from_coordinated_subject<'a>(
    group: &CoordinationGroup<'a>,
    tokens: &[Token<'a>],
    morphosyntax: &MorphosyntaxDocument<'a>,
    islands: &SyntacticIslandMap,
) -> Option<ClauseCore<'a>> {
    let edge = coordinated_subject_predicate_edge(group, morphosyntax, islands, tokens)?;
    if !edge.confidence.is_actionable() || !edge.blockers.is_empty() {
        return None;
    }
    let subject_island = islands.island_for_token(edge.left.token_index.get())?;
    let predicate_island = islands.island_for_token(edge.right.token_index.get())?;
    if subject_island.id != predicate_island.id || !subject_island.is_actionable() {
        return None;
    }
    let predicate_kind = clause_predicate_kind(&edge.right.analyses);
    if predicate_kind == ClausePredicateKind::Ambiguous {
        return None;
    }
    Some(ClauseCore {
        id: 0,
        island_id: subject_island.id,
        subject: edge.left,
        subject_span: group.span,
        coordination_group_id: Some(group.id),
        predicate: edge.right,
        subject_position: ClauseSubjectPosition::Preposed,
        predicate_kind,
        source: ClauseCoreSource::CoordinatedSubjectPredicateAgreement,
        span: edge.span,
        confidence: edge.confidence.min(subject_island.confidence),
        blockers: Vec::new(),
    })
}

fn clause_predicate_kind(analyses: &[crate::morph::MorphAnalysis]) -> ClausePredicateKind {
    let mut kinds = analyses.iter().map(clause_predicate_analysis_kind);
    let Some(Some(first)) = kinds.next() else {
        return ClausePredicateKind::Ambiguous;
    };
    if kinds.all(|kind| kind == Some(first)) {
        first
    } else {
        ClausePredicateKind::Ambiguous
    }
}

fn clause_predicate_analysis_kind(
    analysis: &crate::morph::MorphAnalysis,
) -> Option<ClausePredicateKind> {
    match analysis.pos {
        crate::morph::PartOfSpeech::Verb
            if analysis.supports_subject_predicate_agreement()
                && analysis.features.verb_form != Some(crate::morph::VerbForm::Infinitive) =>
        {
            Some(ClausePredicateKind::FiniteVerb)
        }
        crate::morph::PartOfSpeech::Predicative
            if analysis.supports_subject_predicate_agreement() =>
        {
            Some(ClausePredicateKind::Predicative)
        }
        crate::morph::PartOfSpeech::Adjective
            if analysis.features.adjective_form == Some(crate::morph::AdjectiveForm::Short) =>
        {
            Some(ClausePredicateKind::ShortAdjective)
        }
        crate::morph::PartOfSpeech::Participle
            if analysis.features.adjective_form == Some(crate::morph::AdjectiveForm::Short) =>
        {
            Some(ClausePredicateKind::ShortParticiple)
        }
        _ => None,
    }
}
