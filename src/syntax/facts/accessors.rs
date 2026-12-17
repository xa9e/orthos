impl<'a> LinguisticFactStore<'a> {
    pub fn new(text: &'a str, morph: &dyn crate::morph::MorphAnalyzer) -> Self {
        let tokens = tokenize(text);
        Self::from_tokens(text, &tokens, morph)
    }

    pub fn tokens(&self) -> &[Token<'a>] {
        &self.tokens
    }

    pub fn disambiguation(&self) -> &DisambiguationTrace {
        &self.disambiguation
    }

    pub fn ambiguity(&self) -> &AmbiguityModel<'a> {
        &self.ambiguity
    }

    pub fn islands(&self) -> &SyntacticIslandMap {
        &self.islands
    }

    pub fn clause_boundaries(&self) -> &ClauseBoundaryMap {
        &self.clause_boundaries
    }

    pub fn nominal_groups(&self) -> &[NominalGroupCandidate<'a>] {
        &self.nominal_groups
    }

    pub fn prepositional_scope_groups(&self) -> &[PrepositionalScopeGroup<'a>] {
        &self.prepositional_scope_groups
    }

    pub fn introductory_constructions(&self) -> &[IntroductoryConstruction<'a>] {
        &self.introductory_constructions
    }

    pub fn clauses(&self) -> &[ClauseCandidate<'a>] {
        &self.clauses
    }

    pub fn predicate_cores(&self) -> &[PredicateCore<'a>] {
        &self.predicate_cores
    }

    pub fn zero_copula_nominal_cores(&self) -> &[ZeroCopulaNominalCore<'a>] {
        &self.zero_copula_nominal_cores
    }

    pub fn clause_cores(&self) -> &[ClauseCore<'a>] {
        &self.clause_cores
    }

    pub fn clause_dependency_graph(&self) -> &ClauseDependencyGraph<'a> {
        &self.clause_dependency_graph
    }

    pub fn relative_clauses(&self) -> &[RelativeClauseCandidate<'a>] {
        &self.relative_clauses
    }

    pub fn morphosyntax(&self) -> &MorphosyntaxDocument<'a> {
        &self.morphosyntax
    }

    pub fn agreement_graph(&self) -> &AgreementGraph<'a> {
        self.agreement_graph.get_or_init(|| {
            AgreementGraph::from_facts(AgreementGraphSource {
                tokens: &self.tokens,
                ambiguity: &self.ambiguity,
                morphosyntax: &self.morphosyntax,
                clauses: &self.clauses,
                relative_clauses: &self.relative_clauses,
                coordination_groups: &self.coordination_groups,
                prepositional_scopes: &self.prepositional_scope_groups,
                islands: &self.islands,
            })
        })
    }

    pub fn coordination_groups(&self) -> &[CoordinationGroup<'a>] {
        &self.coordination_groups
    }

    /// Non-lexical readings are collected once, independently of graph
    /// construction. Synthetic fronted relatives use the very same facts.
    pub fn nominal_references(&self) -> &NominalReferenceIndex {
        self.nominal_references.get_or_init(|| {
            NominalReferenceIndex::from_candidates(collect_nominal_references(
                &self.tokens,
                &self.ambiguity,
                &self.islands,
                &self.coordination_groups,
            ))
        })
    }

    pub fn nominal_attachment_evidence(
        &self,
        edge: &AgreementGraphEdge<'_>,
    ) -> NominalAttachmentEvidence {
        resolve_nominal_attachment(self, edge)
    }

    pub fn nominal_attachment_decision(
        &self,
        edge: &AgreementGraphEdge<'_>,
    ) -> NominalAttachmentDecision {
        self.nominal_attachment_evidence(edge).decision
    }

    /// Report-only conflicts outside the graph, ordered by relative pronoun.
    /// The graph decides unique attachments first; it never needs this cache.
    pub fn relative_alternative_conflicts(&self) -> &[RelativeAlternativeConflict<'a>] {
        self.relative_alternative_conflicts
            .get_or_init(|| collect_relative_alternative_conflicts(self))
    }

    pub fn coordination_series(&self) -> &[CoordinationSeries<'a>] {
        self.coordination_series.get_or_init(|| {
            coordination_series_from_facts(CoordinationSeriesSource {
                text: self.text,
                tokens: &self.tokens,
                ambiguity: &self.ambiguity,
                groups: &self.coordination_groups,
                predicate_cores: &self.predicate_cores,
                islands: &self.islands,
            })
        })
    }

    pub fn clause_coordination_links(&self) -> &[ClauseCoordinationLink<'a>] {
        self.clause_coordination_links.get_or_init(|| {
            clause_coordination_links_from_facts(ClauseCoordinationSource {
                text: self.text,
                tokens: &self.tokens,
                ambiguity: &self.ambiguity,
                predicate_cores: &self.predicate_cores,
                clause_cores: &self.clause_cores,
                clause_dependencies: &self.clause_dependency_graph,
                prepositional_scopes: &self.prepositional_scope_groups,
                introductory_constructions: &self.introductory_constructions,
                islands: &self.islands,
            }, &self.sentences)
        })
    }

    pub fn punctuation_slots(&self) -> &[PunctuationSlot<'a>] {
        self.punctuation_slots.get_or_init(|| {
            punctuation_slots_from_facts(&self.tokens, &self.ambiguity, &self.islands, &self.clauses, &self.coordination_groups)
        })
    }

    pub fn government_frames(&self) -> &[GovernmentFrame<'a>] {
        self.government_frames.get_or_init(|| {
            let mut frames = government_frames_from_facts(
                &self.tokens, &self.ambiguity, &self.morphosyntax, &self.islands, &self.clause_boundaries,
            );
            block_direct_frames_for_fronted_object_subjects(self, &mut frames);
            frames
        })
    }

    pub fn constructions(&self) -> &[ConstructionPatternMatch<'a>] {
        self.constructions.get_or_init(|| {
            construction_matches_from_facts(&self.morphosyntax, &self.clauses, &self.nominal_groups, &self.islands)
        })
    }

    pub fn document_context(&self) -> &DocumentContext<'a> {
        self.document_context.get_or_init(|| {
            DocumentContext::from_document_spans(self.text, &self.tokens, &self.sentences, &self.technical)
        })
    }

    pub fn diagnostic_ledger(&self) -> &DiagnosticLedger {
        self.diagnostic_ledger.get_or_init(|| {
            DiagnosticLedger::from_facts_with_attachments(
                self.agreement_graph(),
                self.government_frames(),
                self.punctuation_slots(),
                self.document_context(),
                self.relative_alternative_conflicts(),
                |edge| Some(self.nominal_attachment_evidence(edge)),
            )
        })
    }

    pub fn summary(&self) -> LinguisticFactStoreSummary {
        LinguisticFactStoreSummary {
            tokens: self.tokens.len(),
            ambiguous_tokens: self
                .ambiguity
                .token_ambiguities()
                .iter()
                .filter(|item| item.class.is_ambiguous())
                .count(),
            islands: self.islands.islands().len(),
            clause_boundaries: self.clause_boundaries.boundaries().len(),
            eliminated_readings: self.disambiguation.eliminations.len(),
            nominal_groups: self.nominal_groups.len(),
            prepositional_scope_groups: self.prepositional_scope_groups.len(),
            introductory_constructions: self.introductory_constructions.len(),
            clauses: self.clauses.len(),
            predicate_cores: self.predicate_cores.len(),
            zero_copula_nominal_cores: self.zero_copula_nominal_cores.len(),
            clause_cores: self.clause_cores.len(),
            clause_dependency_links: self.clause_dependency_graph.links().len(),
            clause_junctions: self.clause_dependency_graph.junctions().len(),
            clause_hierarchy_nodes: self.clause_dependency_graph.hierarchy().nodes().len(),
            clause_hierarchy_roots: self.clause_dependency_graph.hierarchy().root_ids().len(),
            clause_hierarchy_max_depth: self.clause_dependency_graph.hierarchy().max_depth(),
            relative_clauses: self.relative_clauses.len(),
            agreement_edges: self.agreement_graph().edges().len(),
            coordination_groups: self.coordination_groups.len(),
            coordination_series: self.coordination_series().len(),
            clause_coordination_links: self.clause_coordination_links().len(),
            punctuation_slots: self.punctuation_slots().len(),
            government_frames: self.government_frames().len(),
            constructions: self.constructions().len(),
            document_terms: self.document_context().terms.len(),
            document_abbreviations: self.document_context().abbreviations.len(),
            glossary_entries: self.document_context().glossary_entries.len(),
            diagnostic_ledger_entries: self.diagnostic_ledger().entries().len(),
            suppressed_diagnostics: self.diagnostic_ledger().suppressed().count(),
        }
    }
}
