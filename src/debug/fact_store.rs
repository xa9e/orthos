#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactStoreDebugSnapshot {
    pub summary: crate::syntax::LinguisticFactStoreSummary,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disambiguation: Vec<crate::syntax::ReadingElimination>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prepositional_scopes: Vec<PrepositionalScopeDebugEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub introductory_constructions: Vec<IntroductoryConstructionDebugEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clause_boundaries: Vec<ClauseBoundaryDebugEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub predicate_cores: Vec<PredicateCoreDebugEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zero_copula_nominal_cores: Vec<ZeroCopulaNominalDebugEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clause_cores: Vec<ClauseCoreDebugEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clause_dependencies: Vec<ClauseDependencyDebugEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clause_junctions: Vec<ClauseJunctionDebugEntry>,
    #[serde(default)]
    pub clause_hierarchy: ClauseDependencyHierarchyDebugSnapshot,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clause_coordinations: Vec<ClauseCoordinationDebugEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub coordination_series: Vec<CoordinationSeriesDebugEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nominal_references: Vec<NominalReferenceDebugEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nominal_attachments: Vec<NominalAttachmentDebugEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relative_clauses: Vec<RelativeClauseDebugEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fronted_relatives: Vec<FrontedRelativeDebugEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relative_alternative_conflicts: Vec<RelativeAlternativeConflictDebugEntry>,
    pub government_frames: Vec<GovernmentFrameDebugEntry>,
}

impl FactStoreDebugSnapshot {
    fn from_store(store: &LinguisticFactStore<'_>, options: &DebugOptions) -> Self {
        Self {
            summary: store.summary(),
            disambiguation: store
                .disambiguation()
                .eliminations
                .iter()
                .take(options.limits.max_fact_items)
                .cloned()
                .collect(),
            prepositional_scopes: store
                .prepositional_scope_groups()
                .iter()
                .take(options.limits.max_fact_items)
                .map(PrepositionalScopeDebugEntry::from_scope)
                .collect(),
            introductory_constructions: store
                .introductory_constructions()
                .iter()
                .take(options.limits.max_fact_items)
                .map(IntroductoryConstructionDebugEntry::from_construction)
                .collect(),
            clause_boundaries: store
                .clause_boundaries()
                .boundaries()
                .iter()
                .take(options.limits.max_fact_items)
                .map(ClauseBoundaryDebugEntry::from_boundary)
                .collect(),
            predicate_cores: store
                .predicate_cores()
                .iter()
                .take(options.limits.max_fact_items)
                .map(PredicateCoreDebugEntry::from_core)
                .collect(),
            zero_copula_nominal_cores: store
                .zero_copula_nominal_cores()
                .iter()
                .take(options.limits.max_fact_items)
                .map(ZeroCopulaNominalDebugEntry::from_core)
                .collect(),
            clause_cores: store
                .clause_cores()
                .iter()
                .take(options.limits.max_fact_items)
                .map(ClauseCoreDebugEntry::from_core)
                .collect(),
            clause_dependencies: store
                .clause_dependency_graph()
                .links()
                .iter()
                .take(options.limits.max_fact_items)
                .map(ClauseDependencyDebugEntry::from_link)
                .collect(),
            clause_junctions: store
                .clause_dependency_graph()
                .junctions()
                .iter()
                .take(options.limits.max_fact_items)
                .map(ClauseJunctionDebugEntry::from_junction)
                .collect(),
            clause_hierarchy: ClauseDependencyHierarchyDebugSnapshot::from_hierarchy(
                store.clause_dependency_graph().hierarchy(),
                options.limits.max_fact_items,
            ),
            clause_coordinations: store
                .clause_coordination_links()
                .iter()
                .take(options.limits.max_fact_items)
                .map(ClauseCoordinationDebugEntry::from_link)
                .collect(),
            coordination_series: store
                .coordination_series()
                .iter()
                .take(options.limits.max_fact_items)
                .map(CoordinationSeriesDebugEntry::from_series)
                .collect(),
            nominal_references: NominalReferenceDebugEntry::collect_from(store, options.limits),
            nominal_attachments: NominalAttachmentDebugEntry::collect_from(store, options.limits),
            relative_clauses: store
                .relative_clauses()
                .iter()
                .take(options.limits.max_fact_items)
                .map(RelativeClauseDebugEntry::from_clause)
                .collect(),
            fronted_relatives: FrontedRelativeDebugEntry::collect_from(store, options.limits),
            relative_alternative_conflicts: RelativeAlternativeConflictDebugEntry::collect_from(
                store,
                options.limits,
            ),
            government_frames: store
                .government_frames()
                .iter()
                .take(options.limits.max_fact_items)
                .map(GovernmentFrameDebugEntry::from_frame)
                .collect(),
        }
    }
}
