#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct RelativeClauseDebugEntry {
    pub antecedent_token: usize,
    pub antecedent: String,
    pub relative_token: usize,
    pub relative_pronoun: String,
    pub predicate_token: usize,
    pub predicate: String,
    pub relative_role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relative_expected_case: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_predicate_token: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_predicate: Option<String>,
    pub span: Span,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closing_gap: Option<Span>,
    pub explicit_closing_comma: bool,
    pub confidence: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blockers: Vec<String>,
}

impl RelativeClauseDebugEntry {
    fn from_clause(clause: &crate::syntax::RelativeClauseCandidate<'_>) -> Self {
        Self {
            antecedent_token: clause.antecedent.token_index.get(),
            antecedent: clause.antecedent.token.text.to_owned(),
            relative_token: clause.relative_pronoun.token_index.get(),
            relative_pronoun: clause.relative_pronoun.token.text.to_owned(),
            predicate_token: clause.predicate.token_index.get(),
            predicate: clause.predicate.token.text.to_owned(),
            relative_role: clause.relative_role.as_str().to_owned(),
            relative_expected_case: clause
                .relative_role
                .expected_case()
                .map(|case| format!("{case:?}")),
            main_predicate_token: clause.main_predicate.as_ref().map(|term| term.token_index.get()),
            main_predicate: clause
                .main_predicate
                .as_ref()
                .map(|term| term.token.text.to_owned()),
            span: clause.span,
            closing_gap: clause.closing_gap,
            explicit_closing_comma: clause.explicit_closing_comma,
            confidence: format!("{:?}", clause.confidence),
            blockers: clause.blockers.iter().map(|reason| format!("{reason:?}")).collect(),
        }
    }
}

/// Neither candidate was selected. Preserve both refutations, without
/// repeating source text or making a report-only fact look like a graph edge.
#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct RelativeAlternativeConflictDebugEntry {
    pub span: Span,
    pub relative_token: usize,
    pub preposition_token: usize,
    pub expected_case: crate::morph::Case,
    pub main_predicate_token: usize,
    pub relative_predicate_token: usize,
    pub alternatives: [RelativeAntecedentConflictDebugEntry; 2],
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct RelativeAntecedentConflictDebugEntry {
    pub candidate_token: usize,
    pub conflicts: Vec<RelativeFeatureConflictDebugEntry>,
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct RelativeFeatureConflictDebugEntry {
    pub feature: String,
    pub expected: String,
    pub observed: String,
}

impl RelativeAlternativeConflictDebugEntry {
    fn collect_from(store: &LinguisticFactStore<'_>, limits: DebugLimits) -> Vec<Self> {
        if limits.max_fact_items == 0 {
            return Vec::new();
        }
        store
            .relative_alternative_conflicts()
            .iter()
            .take(limits.max_fact_items)
            .map(|fact| Self {
                span: fact.span,
                relative_token: fact.relative_pronoun.token_index.get(),
                preposition_token: fact.preposition.get(),
                expected_case: fact.expected_case,
                main_predicate_token: fact.main_predicate.token_index.get(),
                relative_predicate_token: fact.relative_predicate.token_index.get(),
                alternatives: fact.alternatives.each_ref().map(|candidate| {
                    RelativeAntecedentConflictDebugEntry {
                        candidate_token: candidate.term.token_index.get(),
                        conflicts: candidate
                            .unification
                            .conflicts()
                            .into_iter()
                            .map(|conflict| RelativeFeatureConflictDebugEntry {
                                feature: format!("{:?}", conflict.feature),
                                expected: conflict.left,
                                observed: conflict.right,
                            })
                            .collect(),
                    }
                }),
            })
            .collect()
    }
}
