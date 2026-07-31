use crate::{Confidence, FalsePositiveRisk, Issue, Rule, RuleStatus, Span};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct FixResult {
    pub text: String,
    pub applied: Vec<AppliedFix>,
    pub skipped: Vec<SkippedFix>,
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct AppliedFix {
    pub rule_id: String,
    pub span: Span,
    pub replacement: String,
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct SkippedFix {
    pub rule_id: String,
    pub span: Span,
    pub reason: FixSkipReason,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FixSkipReason {
    MissingReplacement,
    InsufficientConfidence,
    InvalidSpan,
    NoOp,
    Duplicate,
    Overlap,
    PostconditionFailed,
}

#[derive(Debug, Clone)]
struct CandidateFix {
    rule_id: String,
    span: Span,
    replacement: String,
}

/// Apply only exact, non-overlapping replacements from diagnostics.
///
/// Ambiguous overlap components are rejected in full: choosing one edit could
/// silently invalidate the other diagnostic after offsets have shifted.
pub fn apply_issue_replacements(text: &str, issues: &[Issue]) -> FixResult {
    apply_issue_replacements_with_policy(text, issues, |_| true)
}

/// Apply replacements only when either the diagnostic has an actionable
/// machine-readable proof or its rule is explicitly high-confidence/low-risk.
pub fn apply_verified_issue_replacements<'a>(
    text: &str,
    issues: &[Issue],
    rules: impl IntoIterator<Item = &'a Rule>,
) -> FixResult {
    let rules_by_id = rules
        .into_iter()
        .map(|rule| (rule.id.as_str(), rule))
        .collect::<HashMap<_, _>>();
    apply_issue_replacements_with_policy(text, issues, |issue| {
        issue_is_verified_for_fix(issue, rules_by_id.get(issue.rule_id.as_str()).copied())
    })
}

fn apply_issue_replacements_with_policy(
    text: &str,
    issues: &[Issue],
    mut policy_allows: impl FnMut(&Issue) -> bool,
) -> FixResult {
    let mut candidates = Vec::new();
    let mut skipped = Vec::new();

    for issue in issues {
        let Some(replacement) = issue.replacement.as_ref() else {
            skipped.push(skipped_fix(issue, FixSkipReason::MissingReplacement));
            continue;
        };
        if !policy_allows(issue) {
            skipped.push(skipped_fix(issue, FixSkipReason::InsufficientConfidence));
            continue;
        }
        if !valid_span(text, issue.span) {
            skipped.push(skipped_fix(issue, FixSkipReason::InvalidSpan));
            continue;
        }
        if &text[issue.span.start..issue.span.end] == replacement {
            skipped.push(skipped_fix(issue, FixSkipReason::NoOp));
            continue;
        }
        candidates.push(CandidateFix {
            rule_id: issue.rule_id.clone(),
            span: issue.span,
            replacement: replacement.clone(),
        });
    }

    candidates.sort_by(|left, right| {
        (
            left.span.start,
            left.span.end,
            &left.replacement,
            &left.rule_id,
        )
            .cmp(&(
                right.span.start,
                right.span.end,
                &right.replacement,
                &right.rule_id,
            ))
    });
    candidates = remove_duplicate_candidates(candidates, &mut skipped);
    let accepted = reject_overlap_components(candidates, &mut skipped);

    let mut fixed = text.to_owned();
    for candidate in accepted.iter().rev() {
        fixed.replace_range(
            candidate.span.start..candidate.span.end,
            &candidate.replacement,
        );
    }

    let applied = accepted
        .into_iter()
        .map(|candidate| AppliedFix {
            rule_id: candidate.rule_id,
            span: candidate.span,
            replacement: candidate.replacement,
        })
        .collect();
    skipped.sort_by_key(|item| {
        (
            item.span.start,
            item.span.end,
            item.rule_id.clone(),
            item.reason,
        )
    });

    FixResult {
        text: fixed,
        applied,
        skipped,
    }
}

/// Re-run the checker after each cumulatively accepted edit and keep only edits
/// whose postconditions hold for the whole document.
///
/// For every accepted edit, the originating rule count must decrease. No rule
/// is allowed to gain a new diagnostic compared with the original baseline.
/// This catches replacements that are morphologically plausible but still
/// wrong in context, without relying on a statistical language model.
pub fn retain_postcondition_safe_fixes(
    text: &str,
    baseline_issues: &[Issue],
    initial: FixResult,
    mut check: impl FnMut(&str) -> anyhow::Result<Vec<Issue>>,
) -> anyhow::Result<FixResult> {
    if initial.applied.is_empty() {
        return Ok(initial);
    }

    let baseline_counts = issue_counts_by_rule(baseline_issues);
    let all_trial_issues = check(&initial.text)?;
    if fix_postconditions_hold(&baseline_counts, &all_trial_issues, &initial.applied) {
        return Ok(initial);
    }

    let mut skipped = initial.skipped;
    if initial.applied.len() == 1 {
        let candidate = initial.applied.into_iter().next().expect("one planned fix");
        skipped.push(SkippedFix {
            rule_id: candidate.rule_id,
            span: candidate.span,
            reason: FixSkipReason::PostconditionFailed,
        });
        return Ok(FixResult {
            text: text.to_owned(),
            applied: Vec::new(),
            skipped,
        });
    }

    let mut accepted = Vec::with_capacity(initial.applied.len());
    for candidate in initial.applied {
        let mut trial = accepted.clone();
        trial.push(candidate.clone());
        let trial_text = apply_applied_fixes(text, &trial);
        let trial_issues = check(&trial_text)?;
        if fix_postconditions_hold(&baseline_counts, &trial_issues, &trial) {
            accepted.push(candidate);
        } else {
            skipped.push(SkippedFix {
                rule_id: candidate.rule_id,
                span: candidate.span,
                reason: FixSkipReason::PostconditionFailed,
            });
        }
    }

    skipped.sort_by_key(|item| {
        (
            item.span.start,
            item.span.end,
            item.rule_id.clone(),
            item.reason,
        )
    });
    Ok(FixResult {
        text: apply_applied_fixes(text, &accepted),
        applied: accepted,
        skipped,
    })
}

fn issue_counts_by_rule(issues: &[Issue]) -> HashMap<&str, usize> {
    let mut counts = HashMap::new();
    for issue in issues {
        *counts.entry(issue.rule_id.as_str()).or_insert(0) += 1;
    }
    counts
}

fn fix_postconditions_hold(
    baseline_counts: &HashMap<&str, usize>,
    trial_issues: &[Issue],
    applied: &[AppliedFix],
) -> bool {
    let trial_counts = issue_counts_by_rule(trial_issues);
    let mut required_decreases = HashMap::<&str, usize>::new();
    for fix in applied {
        *required_decreases.entry(fix.rule_id.as_str()).or_insert(0) += 1;
    }

    if required_decreases
        .iter()
        .any(|(rule_id, required)| baseline_counts.get(rule_id).copied().unwrap_or(0) < *required)
    {
        return false;
    }

    for (rule_id, trial_count) in &trial_counts {
        let baseline_count = baseline_counts.get(rule_id).copied().unwrap_or(0);
        let required = required_decreases.get(rule_id).copied().unwrap_or(0);
        if *trial_count > baseline_count.saturating_sub(required) {
            return false;
        }
    }
    for (rule_id, required) in required_decreases {
        let baseline_count = baseline_counts.get(rule_id).copied().unwrap_or(0);
        let trial_count = trial_counts.get(rule_id).copied().unwrap_or(0);
        if trial_count > baseline_count.saturating_sub(required) {
            return false;
        }
    }
    true
}

fn apply_applied_fixes(text: &str, fixes: &[AppliedFix]) -> String {
    let mut fixed = text.to_owned();
    for fix in fixes.iter().rev() {
        fixed.replace_range(fix.span.start..fix.span.end, &fix.replacement);
    }
    fixed
}

fn issue_is_verified_for_fix(issue: &Issue, rule: Option<&Rule>) -> bool {
    if issue
        .proof
        .as_ref()
        .is_some_and(crate::syntax::DiagnosticProof::is_actionable)
    {
        return true;
    }

    rule.is_some_and(|rule| {
        rule.status == RuleStatus::Implemented
            && rule.confidence == Some(Confidence::High)
            && rule.false_positive_risk == Some(FalsePositiveRisk::Low)
    })
}

fn valid_span(text: &str, span: Span) -> bool {
    span.start <= span.end
        && span.end <= text.len()
        && text.is_char_boundary(span.start)
        && text.is_char_boundary(span.end)
}

fn remove_duplicate_candidates(
    candidates: Vec<CandidateFix>,
    skipped: &mut Vec<SkippedFix>,
) -> Vec<CandidateFix> {
    let mut unique: Vec<CandidateFix> = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        if unique.last().is_some_and(|previous| {
            previous.span == candidate.span && previous.replacement == candidate.replacement
        }) {
            skipped.push(SkippedFix {
                rule_id: candidate.rule_id,
                span: candidate.span,
                reason: FixSkipReason::Duplicate,
            });
        } else {
            unique.push(candidate);
        }
    }
    unique
}

fn reject_overlap_components(
    candidates: Vec<CandidateFix>,
    skipped: &mut Vec<SkippedFix>,
) -> Vec<CandidateFix> {
    let mut accepted = Vec::with_capacity(candidates.len());
    let mut component_start = 0usize;

    while component_start < candidates.len() {
        let mut component_end = component_start + 1;
        let mut furthest_end = candidates[component_start].span.end;
        while component_end < candidates.len()
            && spans_overlap_component(&candidates[component_end], furthest_end)
        {
            furthest_end = furthest_end.max(candidates[component_end].span.end);
            component_end += 1;
        }

        if component_end - component_start == 1 {
            accepted.push(candidates[component_start].clone());
        } else {
            for candidate in &candidates[component_start..component_end] {
                skipped.push(SkippedFix {
                    rule_id: candidate.rule_id.clone(),
                    span: candidate.span,
                    reason: FixSkipReason::Overlap,
                });
            }
        }
        component_start = component_end;
    }

    accepted
}

fn spans_overlap_component(candidate: &CandidateFix, furthest_end: usize) -> bool {
    candidate.span.start < furthest_end
        || (candidate.span.start == furthest_end && candidate.span.start == candidate.span.end)
}

fn skipped_fix(issue: &Issue, reason: FixSkipReason) -> SkippedFix {
    SkippedFix {
        rule_id: issue.rule_id.clone(),
        span: issue.span,
        reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Position, Severity};

    fn issue(rule_id: &str, span: Span, replacement: Option<&str>) -> Issue {
        Issue {
            rule_id: rule_id.to_owned(),
            severity: Severity::Error,
            message: String::new(),
            span,
            start: Position { line: 1, column: 1 },
            end: Position { line: 1, column: 1 },
            replacement: replacement.map(str::to_owned),
            suggestion: None,
            explanation: None,
            source_refs: Vec::new(),
            excerpt: String::new(),
            proof: None,
        }
    }

    #[test]
    fn applies_non_overlapping_cyrillic_edits_in_reverse_offset_order() {
        let text = "Девочка пришёл. Два дом.";
        let subject = Span::new(0, "Девочка пришёл".len());
        let quantity_start = text.find("Два дом").expect("fixture phrase");
        let quantity = Span::new(quantity_start, quantity_start + "Два дом".len());
        let result = apply_issue_replacements(
            text,
            &[
                issue("subject", subject, Some("Девочка пришла")),
                issue("quantity", quantity, Some("Два дома")),
            ],
        );

        assert_eq!(result.text, "Девочка пришла. Два дома.");
        assert_eq!(result.applied.len(), 2);
        assert!(result.skipped.is_empty());
    }

    #[test]
    fn rejects_whole_overlap_component_instead_of_guessing() {
        let text = "красивый машина";
        let result = apply_issue_replacements(
            text,
            &[
                issue("phrase", Span::new(0, text.len()), Some("красивая машина")),
                issue("word", Span::new(0, "красивый".len()), Some("красивая")),
            ],
        );

        assert_eq!(result.text, text);
        assert!(result.applied.is_empty());
        assert_eq!(
            result
                .skipped
                .iter()
                .filter(|item| item.reason == FixSkipReason::Overlap)
                .count(),
            2
        );
    }

    fn policy_rule(id: &str, confidence: &str, risk: &str) -> Rule {
        serde_yaml_ng::from_str(&format!(
            r#"
id: {id}
title: Policy fixture
domain: typography
level: basic
status: implemented
severity: warning
source_refs: [project_internal]
detector:
  kind: regex
  pattern: x
  message: x
  replacement: y
examples:
  valid: [y]
  invalid: [x]
confidence: {confidence}
false_positive_risk: {risk}
"#
        ))
        .expect("policy fixture parses")
    }

    #[test]
    fn verified_policy_accepts_high_confidence_low_risk_surface_fix() {
        let text = "x";
        let issue = issue("surface", Span::new(0, 1), Some("y"));
        let rule = policy_rule("surface", "high", "low");

        let result = apply_verified_issue_replacements(text, &[issue], [&rule]);

        assert_eq!(result.text, "y");
        assert_eq!(result.applied.len(), 1);
        assert!(result.skipped.is_empty());
    }

    #[test]
    fn verified_policy_rejects_unproven_medium_confidence_fix() {
        let text = "x";
        let issue = issue("medium", Span::new(0, 1), Some("y"));
        let rule = policy_rule("medium", "medium", "medium");

        let result = apply_verified_issue_replacements(text, &[issue], [&rule]);

        assert_eq!(result.text, "x");
        assert!(result.applied.is_empty());
        assert_eq!(
            result.skipped[0].reason,
            FixSkipReason::InsufficientConfidence
        );
    }

    #[test]
    fn verified_policy_accepts_actionable_proof_despite_conservative_rule_metadata() {
        let text = "x";
        let mut issue = issue("proven", Span::new(0, 1), Some("y"));
        issue.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::AgreementConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "fixture".to_owned(),
                expected: vec!["y".to_owned()],
                observed: vec!["x".to_owned()],
                span: Span::new(0, 1),
            }),
        );
        let rule = policy_rule("proven", "low", "high");

        let result = apply_verified_issue_replacements(text, &[issue], [&rule]);

        assert_eq!(result.text, "y");
        assert_eq!(result.applied.len(), 1);
    }

    #[test]
    fn postcondition_validation_batches_safe_fixes_into_one_checker_run() {
        use std::cell::Cell;

        let text = "x z";
        let baseline = vec![
            issue("first", Span::new(0, 1), Some("y")),
            issue("second", Span::new(2, 3), Some("q")),
        ];
        let initial = apply_issue_replacements(text, &baseline);
        let calls = Cell::new(0usize);

        let result = retain_postcondition_safe_fixes(text, &baseline, initial, |candidate| {
            calls.set(calls.get() + 1);
            assert_eq!(candidate, "y q");
            Ok(Vec::new())
        })
        .expect("postcondition check succeeds");

        assert_eq!(result.text, "y q");
        assert_eq!(result.applied.len(), 2);
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn postcondition_validation_keeps_fix_that_removes_its_issue() {
        let text = "x";
        let baseline = vec![issue("rule", Span::new(0, 1), Some("y"))];
        let initial = apply_issue_replacements(text, &baseline);

        let result = retain_postcondition_safe_fixes(text, &baseline, initial, |candidate| {
            assert_eq!(candidate, "y");
            Ok(Vec::new())
        })
        .expect("postcondition check succeeds");

        assert_eq!(result.text, "y");
        assert_eq!(result.applied.len(), 1);
        assert!(result.skipped.is_empty());
    }

    #[test]
    fn postcondition_validation_rejects_fix_when_original_issue_survives() {
        let text = "x";
        let baseline = vec![issue("rule", Span::new(0, 1), Some("y"))];
        let initial = apply_issue_replacements(text, &baseline);

        let result = retain_postcondition_safe_fixes(text, &baseline, initial, |_| {
            Ok(vec![issue("rule", Span::new(0, 1), None)])
        })
        .expect("postcondition check succeeds");

        assert_eq!(result.text, text);
        assert!(result.applied.is_empty());
        assert_eq!(result.skipped[0].reason, FixSkipReason::PostconditionFailed);
    }

    #[test]
    fn postcondition_validation_rejects_fix_that_creates_another_issue() {
        let text = "x";
        let baseline = vec![issue("rule", Span::new(0, 1), Some("y"))];
        let initial = apply_issue_replacements(text, &baseline);

        let result = retain_postcondition_safe_fixes(text, &baseline, initial, |_| {
            Ok(vec![issue("new-rule", Span::new(0, 1), None)])
        })
        .expect("postcondition check succeeds");

        assert_eq!(result.text, text);
        assert!(result.applied.is_empty());
        assert_eq!(result.skipped[0].reason, FixSkipReason::PostconditionFailed);
    }

    #[test]
    fn postcondition_validation_keeps_safe_prefix_of_cumulative_fixes() {
        let text = "x z";
        let baseline = vec![
            issue("first", Span::new(0, 1), Some("y")),
            issue("second", Span::new(2, 3), Some("q")),
        ];
        let initial = apply_issue_replacements(text, &baseline);

        let result = retain_postcondition_safe_fixes(text, &baseline, initial, |candidate| {
            if candidate == "y z" {
                Ok(vec![issue("second", Span::new(2, 3), Some("q"))])
            } else {
                Ok(vec![issue("new-rule", Span::new(0, 1), None)])
            }
        })
        .expect("postcondition check succeeds");

        assert_eq!(result.text, "y z");
        assert_eq!(result.applied.len(), 1);
        assert_eq!(result.applied[0].rule_id, "first");
        assert_eq!(result.skipped[0].rule_id, "second");
        assert_eq!(result.skipped[0].reason, FixSkipReason::PostconditionFailed);
    }

    #[test]
    fn applies_one_copy_of_identical_edits() {
        let text = "незнаю";
        let span = Span::new(0, text.len());
        let result = apply_issue_replacements(
            text,
            &[
                issue("first", span, Some("не знаю")),
                issue("second", span, Some("не знаю")),
            ],
        );

        assert_eq!(result.text, "не знаю");
        assert_eq!(result.applied.len(), 1);
        assert_eq!(result.skipped[0].reason, FixSkipReason::Duplicate);
    }
}
