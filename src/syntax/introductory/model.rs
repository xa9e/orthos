#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum IntroductoryConstructionKind {
    StableInitialPhrase,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum IntroductoryConstructionBlocker {
    CrossIsland,
    UnsafeSeparator,
    MissingContinuation,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IntroductoryConstruction<'a> {
    pub id: usize,
    pub kind: IntroductoryConstructionKind,
    pub canonical: String,
    pub token_range: crate::analysis::TokenRange,
    pub tokens: Vec<Token<'a>>,
    pub span: Span,
    pub comma_span: Option<Span>,
    pub separator_gap: Span,
    pub continuation_token: Option<crate::analysis::TokenIndex>,
    pub confidence: SyntaxConfidence,
    pub blockers: Vec<IntroductoryConstructionBlocker>,
}

impl IntroductoryConstruction<'_> {
    pub fn is_actionable(&self) -> bool {
        self.confidence.is_actionable() && self.blockers.is_empty()
    }

    pub fn requires_closing_comma(&self) -> bool {
        self.is_actionable() && self.comma_span.is_none() && self.separator_gap.start < self.separator_gap.end
    }
}

const STABLE_INITIAL_INTRODUCTORY_PHRASES: &[(&str, &[&str])] = &[
    ("в частности", &["в", "частности"]),
    ("иными словами", &["иными", "словами"]),
    ("более того", &["более", "того"]),
    ("как правило", &["как", "правило"]),
];
