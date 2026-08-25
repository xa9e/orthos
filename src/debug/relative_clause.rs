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
