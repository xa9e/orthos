use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Eq, PartialEq, Serialize)]
pub struct Issue {
    pub rule_id: crate::corpus::RuleId,
    pub severity: crate::corpus::Severity,
    pub message: String,
    pub span: Span,
    pub start: Position,
    pub end: Position,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replacement: Option<String>,
    /// Mutually exclusive, manually selectable alternatives. Never an auto-fix.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub alternatives: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explanation: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_refs: Vec<crate::corpus::SourceRefId>,
    pub excerpt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof: Option<crate::syntax::DiagnosticProof>,
}

impl Issue {
    /// Options are valid only for this span and the checked review scope.
    /// A client must additionally discard an old result after any text change.
    pub fn review_alternatives(&self, text: &str) -> &[String] {
        if self.replacement.is_none()
            && self.proof.as_ref().is_some_and(|proof| {
                proof.matches_lexical_choices(text, self.span, &self.alternatives)
            })
        {
            &self.alternatives
        } else {
            &[]
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Deserialize, Serialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Deserialize, Serialize)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}
