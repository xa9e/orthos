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
    relative_clauses: Vec<RelativeClauseCandidate<'a>>,
    morphosyntax: MorphosyntaxDocument<'a>,
    agreement_graph: AgreementGraph<'a>,
    coordination_groups: Vec<CoordinationGroup<'a>>,
    coordination_series: Vec<CoordinationSeries<'a>>,
    clause_coordination_links: Vec<ClauseCoordinationLink<'a>>,
    punctuation_slots: Vec<PunctuationSlot<'a>>,
    government_frames: Vec<GovernmentFrame<'a>>,
    constructions: Vec<ConstructionPatternMatch<'a>>,
    document_context: DocumentContext<'a>,
    diagnostic_ledger: DiagnosticLedger,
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
        let morphosyntax = MorphosyntaxDocument::from_tokens_with_analyses_and_surface_analyses(
            tokens,
            |token_index| readings[token_index].clone(),
            |surface| analyses_for_surface(surface),
        );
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
        let coordination_groups = coordination_groups_from_facts(tokens, &ambiguity, &islands);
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
        let coordination_series = coordination_series_from_facts(CoordinationSeriesSource {
            text,
            tokens,
            ambiguity: &ambiguity,
            groups: &coordination_groups,
            predicate_cores: &predicate_cores,
            islands: &islands,
        });
        let clause_coordination_links = clause_coordination_links_from_facts(
            ClauseCoordinationSource {
                text,
                tokens,
                ambiguity: &ambiguity,
                predicate_cores: &predicate_cores,
                clause_cores: &clause_cores,
                clause_dependencies: &clause_dependency_graph,
                prepositional_scopes: &prepositional_scope_groups,
                introductory_constructions: &introductory_constructions,
                islands: &islands,
            },
        );
        let agreement_graph = AgreementGraph::from_facts(AgreementGraphSource {
            tokens,
            ambiguity: &ambiguity,
            morphosyntax: &morphosyntax,
            clauses: &clauses,
            relative_clauses: &relative_clauses,
            coordination_groups: &coordination_groups,
            prepositional_scopes: &prepositional_scope_groups,
            islands: &islands,
        });
        let punctuation_slots = punctuation_slots_from_facts(tokens, &ambiguity, &islands, &clauses, &coordination_groups);
        let government_frames = government_frames_from_facts(
            tokens,
            &ambiguity,
            &morphosyntax,
            &islands,
            &clause_boundaries,
        );
        let document_context = DocumentContext::from_document_spans(text, tokens, sentences, technical);
        let constructions = construction_matches_from_facts(
            &morphosyntax,
            &clauses,
            &nominal_groups,
            &islands,
        );
        let diagnostic_ledger = DiagnosticLedger::from_facts(
            &agreement_graph,
            &government_frames,
            &punctuation_slots,
            &document_context,
        );

        Self {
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
            relative_clauses,
            morphosyntax,
            agreement_graph,
            coordination_groups,
            coordination_series,
            clause_coordination_links,
            punctuation_slots,
            government_frames,
            constructions,
            document_context,
            diagnostic_ledger,
        }
    }
}
