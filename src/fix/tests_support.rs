    use super::*;
    use crate::{Position, Rule, Severity};
    use std::collections::BTreeSet;

    fn issue(rule_id: &str, span: Span, replacement: Option<&str>) -> Issue {
        Issue {
            rule_id: crate::corpus::RuleId::new(rule_id).unwrap(),
            severity: Severity::Error,
            message: String::new(),
            span,
            start: Position { line: 1, column: 1 },
            end: Position { line: 1, column: 1 },
            replacement: replacement.map(str::to_owned),
            alternatives: Vec::new(),
            suggestion: None,
            explanation: None,
            source_refs: Vec::new(),
            excerpt: String::new(),
            proof: None,
        }
    }

    fn trusted_rule_ids(rules: &[Rule]) -> BTreeSet<crate::corpus::RuleId> {
        rules
            .iter()
            .filter(|rule| rule.is_trusted_auto_fix_policy())
            .map(|rule| rule.id.clone())
            .collect()
    }
