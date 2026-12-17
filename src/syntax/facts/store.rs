#[derive(Debug, Clone, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LinguisticFactStoreSummary {
    pub tokens: usize,
    pub ambiguous_tokens: usize,
    pub islands: usize,
    pub nominal_groups: usize,
    #[serde(default)]
    pub prepositional_scope_groups: usize,
    #[serde(default)]
    pub introductory_constructions: usize,
    #[serde(default)]
    pub clause_boundaries: usize,
    #[serde(default)]
    pub eliminated_readings: usize,
    pub clauses: usize,
    #[serde(default)]
    pub predicate_cores: usize,
    #[serde(default)]
    pub zero_copula_nominal_cores: usize,
    #[serde(default)]
    pub clause_cores: usize,
    #[serde(default)]
    pub clause_dependency_links: usize,
    #[serde(default)]
    pub clause_junctions: usize,
    #[serde(default)]
    pub clause_hierarchy_nodes: usize,
    #[serde(default)]
    pub clause_hierarchy_roots: usize,
    #[serde(default)]
    pub clause_hierarchy_max_depth: Option<usize>,
    pub relative_clauses: usize,
    pub agreement_edges: usize,
    pub coordination_groups: usize,
    #[serde(default)]
    pub coordination_series: usize,
    #[serde(default)]
    pub clause_coordination_links: usize,
    pub punctuation_slots: usize,
    pub government_frames: usize,
    pub constructions: usize,
    pub document_terms: usize,
    pub document_abbreviations: usize,
    pub glossary_entries: usize,
    pub diagnostic_ledger_entries: usize,
    pub suppressed_diagnostics: usize,
}

pub struct LinguisticFactStore<'a> {
    text: &'a str,
    sentences: Vec<SentenceSpan>,
    technical: Vec<crate::technical::TechnicalSpan>,
    tokens: Vec<Token<'a>>,
    disambiguation: DisambiguationTrace,
    ambiguity: AmbiguityModel<'a>,
    islands: SyntacticIslandMap,
    clause_boundaries: ClauseBoundaryMap,
    nominal_groups: Vec<NominalGroupCandidate<'a>>,
    prepositional_scope_groups: Vec<PrepositionalScopeGroup<'a>>,
    introductory_constructions: Vec<IntroductoryConstruction<'a>>,
    clauses: Vec<ClauseCandidate<'a>>,
    predicate_cores: Vec<PredicateCore<'a>>,
    zero_copula_nominal_cores: Vec<ZeroCopulaNominalCore<'a>>,
    clause_cores: Vec<ClauseCore<'a>>,
    clause_dependency_graph: ClauseDependencyGraph<'a>,
    fronted_relatives: std::sync::OnceLock<Vec<FrontedRelativeWitness>>,
    relative_clauses: Vec<RelativeClauseCandidate<'a>>,
    morphosyntax: MorphosyntaxDocument<'a>,
    agreement_graph: std::sync::OnceLock<AgreementGraph<'a>>,
    coordination_groups: Vec<CoordinationGroup<'a>>,
    nominal_references: std::sync::OnceLock<NominalReferenceIndex>,
    relative_alternative_conflicts: std::sync::OnceLock<Vec<RelativeAlternativeConflict<'a>>>,
    coordination_series: std::sync::OnceLock<Vec<CoordinationSeries<'a>>>,
    clause_coordination_links: std::sync::OnceLock<Vec<ClauseCoordinationLink<'a>>>,
    punctuation_slots: std::sync::OnceLock<Vec<PunctuationSlot<'a>>>,
    government_frames: std::sync::OnceLock<Vec<GovernmentFrame<'a>>>,
    constructions: std::sync::OnceLock<Vec<ConstructionPatternMatch<'a>>>,
    document_context: std::sync::OnceLock<DocumentContext<'a>>,
    diagnostic_ledger: std::sync::OnceLock<DiagnosticLedger>,
}

impl<'a> LinguisticFactStore<'a> {
    pub fn from_tokens(
        text: &'a str,
        tokens: &[Token<'a>],
        morph: &dyn crate::morph::MorphAnalyzer,
    ) -> Self {
        Self::from_tokens_with_analyses_and_surface_analyses(
            text,
            tokens,
            |token_index| morph.analyze(tokens[token_index].text),
            |surface| morph.analyze(surface),
        )
    }

    pub fn from_tokens_with_analyses(
        text: &'a str,
        tokens: &[Token<'a>],
        analyses_for_token: impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
    ) -> Self {
        Self::from_tokens_with_analyses_and_surface_analyses(
            text,
            tokens,
            analyses_for_token,
            |_| Vec::new(),
        )
    }

    pub fn from_tokens_with_analyses_and_surface_analyses(
        text: &'a str,
        tokens: &[Token<'a>],
        analyses_for_token: impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
        analyses_for_surface: impl Fn(&str) -> Vec<crate::morph::MorphAnalysis>,
    ) -> Self {
        let sentences = sentence_spans(text);
        let technical = crate::technical::technical_spans(text, tokens);
        Self::from_document_spans(text, tokens, analyses_for_token, analyses_for_surface, &sentences, &technical)
    }

    pub(crate) fn from_document_spans(
        text: &'a str,
        tokens: &[Token<'a>],
        analyses_for_token: impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
        analyses_for_surface: impl Fn(&str) -> Vec<crate::morph::MorphAnalysis>,
        sentences: &[SentenceSpan],
        technical: &[crate::technical::TechnicalSpan],
    ) -> Self {
        // Contextual disambiguation runs first: every downstream fact layer
        // sees the reduced reading sets, and the trace keeps the proofs.
        let mut readings = (0..tokens.len())
            .map(|token_index| {
                if matches!(tokens[token_index].kind, TokenKind::Word | TokenKind::Number) {
                    crate::morph::prefer_specific_inflection_analyses(
                        crate::morph::prefer_project_analyses(analyses_for_token(token_index)),
                    )
                } else {
                    Vec::new()
                }
            })
            .collect::<Vec<_>>();
        let disambiguation = disambiguate_readings(
            tokens,
            &mut readings,
            &SYNTAX_PREPOSITION_GOVERNMENT,
            &SYNTAX_VERB_GOVERNMENT,
            &SYNTAX_ADJECTIVE_GOVERNMENT,
        );
        let ambiguity =
            AmbiguityModel::from_tokens_with_analyses(tokens, |token_index| readings[token_index].clone());
        let islands = SyntacticIslandMap::from_sentences(text, tokens, sentences);
        let clause_boundaries = ClauseBoundaryMap::from_sentences(text, tokens, sentences);
        let nominal_groups = short_nominal_group_candidates(tokens, 3);
        let clauses = clause_candidates_from_islands(tokens, &ambiguity, &islands);
        let mut morphosyntax = MorphosyntaxDocument::from_tokens_with_analyses_and_surface_analyses(
            tokens,
            |token_index| readings[token_index].clone(),
            |surface| analyses_for_surface(surface),
        );
        let coordination_groups = coordination_groups_from_facts(tokens, &ambiguity, &islands);
        let nominal_references = std::sync::OnceLock::new();
        retarget_shared_head_participles(tokens, &ambiguity, &islands, &mut morphosyntax, || {
            nominal_references.get_or_init(|| {
                NominalReferenceIndex::from_candidates(collect_nominal_references(
                    tokens, &ambiguity, &islands, &coordination_groups,
                ))
            })
        });
        let prepositional_scope_groups =
            prepositional_scope_groups_from_facts(tokens, &ambiguity, &morphosyntax, &islands);
        let introductory_constructions =
            introductory_constructions_for_sentences(tokens, &islands, sentences);
        let mut predicate_cores =
            predicate_cores_from_facts(tokens, &ambiguity, &islands, &analyses_for_surface);
        let zero_copula_nominal_cores = zero_copula_nominal_cores_for_sentences(
            tokens,
            &ambiguity,
            &clause_boundaries,
            &predicate_cores,
            &islands,
            sentences,
        );
        for core in zero_copula_nominal_cores.iter().filter(|core| core.is_actionable()) {
            predicate_cores.push(core.to_predicate_core(predicate_cores.len()));
        }
        let clause_cores = clause_cores_from_facts(
            tokens,
            &morphosyntax,
            &zero_copula_nominal_cores,
            &coordination_groups,
            &islands,
        );
        let clause_dependency_graph = ClauseDependencyGraph::from_sentences(
            text,
            tokens,
            &clause_boundaries,
            &predicate_cores,
            &islands,
            sentences,
        );
        let relative_clauses = relative_clause_candidates_from_facts(
            tokens,
            &ambiguity,
            &morphosyntax,
            &clause_boundaries,
        );

        Self {
            text,
            sentences: sentences.to_vec(),
            technical: technical.to_vec(),
            tokens: tokens.to_vec(),
            disambiguation,
            ambiguity,
            islands,
            clause_boundaries,
            nominal_groups,
            prepositional_scope_groups,
            introductory_constructions,
            clauses,
            predicate_cores,
            zero_copula_nominal_cores,
            clause_cores,
            clause_dependency_graph,
            fronted_relatives: std::sync::OnceLock::new(),
            relative_clauses,
            morphosyntax,
            agreement_graph: std::sync::OnceLock::new(),
            coordination_groups,
            nominal_references,
            relative_alternative_conflicts: std::sync::OnceLock::new(),
            coordination_series: std::sync::OnceLock::new(),
            clause_coordination_links: std::sync::OnceLock::new(),
            punctuation_slots: std::sync::OnceLock::new(),
            government_frames: std::sync::OnceLock::new(),
            constructions: std::sync::OnceLock::new(),
            document_context: std::sync::OnceLock::new(),
            diagnostic_ledger: std::sync::OnceLock::new(),
        }
    }
}
