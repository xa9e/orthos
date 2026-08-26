#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::{Domain, Examples, Level, RuleId, RuleStatus, Severity};
    use crate::morph::{MorphAnalysis, MorphAnalyzer, MorphLexicon};
    use crate::syntax::DiagnosticProofKind;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Debug)]
    struct CountingMorphAnalyzer {
        inner: MorphLexicon,
        calls: AtomicUsize,
    }

    impl CountingMorphAnalyzer {
        fn demo() -> Self {
            Self {
                inner: MorphLexicon::demo(),
                calls: AtomicUsize::new(0),
            }
        }

        fn calls(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }
    }

    impl MorphAnalyzer for CountingMorphAnalyzer {
        fn analyze(&self, token: &str) -> Vec<MorphAnalysis> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.inner.analyze(token)
        }
    }

    fn rule(detector: Detector) -> Rule {
        Rule {
            id: RuleId::new("ru.test.detector").unwrap(),
            title: "T".to_string(),
            domain: Domain::Grammar,
            level: Level::Basic,
            status: RuleStatus::Implemented,
            severity: Severity::Warning,
            source_refs: Vec::new(),
            rationale: None,
            explanation: None,
            suggestion: None,
            requires: Vec::new(),
            tags: Vec::new(),
            rule_family: None,
            confidence: None,
            false_positive_risk: None,
            pattern: None,
            constraints: Vec::new(),
            exceptions: Vec::new(),
            evidence: Vec::new(),
            supersedes: Vec::new(),
            related_rules: Vec::new(),
            implementation_notes: None,
            examples: Examples::default(),
            detector,
        }
    }

    fn ctx<'a>(analysis: &'a AnalysisContext<'a>) -> DetectorContext<'a> {
        DetectorContext::new(analysis)
    }

    include!("tests/basics.rs");
    include!("tests/single_edit.rs");
    include!("tests/government.rs");
    include!("tests/adjective_government.rs");
    include!("tests/numerals_core.rs");
    include!("tests/negated_participle.rs");
    include!("tests/nn_participle.rs");
    include!("tests/ne_opposition.rs");
    include!("tests/clitics_de.rs");
    include!("tests/collectives_a.rs");
    include!("tests/collectives_b.rs");
    include!("tests/collectives_modified.rs");
    include!("tests/quantity.rs");
    include!("tests/quantity_ranges.rs");
    include!("tests/agreement.rs");
    include!("tests/subject_predicate_expanded.rs");
    include!("tests/nominal_modifier_expanded.rs");
    include!("tests/agreement_replacement.rs");
    include!("tests/coordinated_subject.rs");
    include!("tests/participle_agreement.rs");
    include!("tests/participle_coordination.rs");
    include!("tests/participle_punctuation.rs");
    include!("tests/relative_government.rs");
    include!("tests/relative_case_expanded.rs");
    include!("tests/relative_animacy.rs");
    include!("tests/relative_coordination_agreement.rs");
    include!("tests/relative_participle.rs");
    include!("tests/document.rs");
}
