use crate::{CheckedIssues, Issue, Span};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

include!("fix/types.rs");

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum FixAuthority {
    /// Deliberate escape hatch used only by the legacy unrestricted API.
    Unrestricted,
    /// Rule metadata itself satisfies the high-confidence/low-risk policy.
    TrustedRulePolicy,
    /// User choice only: never part of the automatic/CLI plan.
    EditorReview,
    /// A runtime DiagnosticProof was validated once into an actionable capability.
    ActionableProof(crate::syntax::DiagnosticProofKind),
}

/// A byte range proven to be ordered, in-bounds, and on UTF-8 character
/// boundaries for one particular source text.
#[derive(Debug, Copy, Clone)]
struct ValidatedTextRange<'text> {
    text: &'text str,
    span: Span,
}

impl<'text> ValidatedTextRange<'text> {
    fn new(text: &'text str, span: Span) -> Option<Self> {
        (span.start <= span.end
            && span.end <= text.len()
            && text.is_char_boundary(span.start)
            && text.is_char_boundary(span.end))
        .then_some(Self { text, span })
    }

    fn span(self) -> Span {
        self.span
    }

    fn start(self) -> usize {
        self.span.start
    }

    fn end(self) -> usize {
        self.span.end
    }

    fn slice(self) -> &'text str {
        &self.text[self.span.start..self.span.end]
    }
}

#[derive(Debug, Clone)]
struct CandidateFix<'text> {
    rule_id: crate::corpus::RuleId,
    range: ValidatedTextRange<'text>,
    replacement: String,
    authority: FixAuthority,
}

/// Apply only exact, non-overlapping replacements from diagnostics.
///
/// Ambiguous overlap components are rejected in full: choosing one edit could
/// silently invalidate the other diagnostic after offsets have shifted.
pub fn apply_issue_replacements(text: &str, issues: &[Issue]) -> PlannedFixes {
    apply_issue_replacements_with_authority(text, issues, |_| Some(FixAuthority::Unrestricted))
}

/// Apply replacements only when either the diagnostic has an actionable
/// machine-readable proof or its rule is explicitly high-confidence/low-risk.
pub fn apply_verified_issue_replacements(text: &str, issues: CheckedIssues<'_>) -> PlannedFixes {
    let trusted_fix_rule_ids = issues.trusted_fix_rule_ids();
    apply_issue_replacements_with_authority(text, issues.as_slice(), |issue| {
        verified_fix_authority(issue, trusted_fix_rule_ids.contains(&issue.rule_id))
    })
}

/// Plan tappable editor suggestions, **not** automatic or bulk edits.
///
/// Includes the normal verified candidates plus strongly supported spelling
/// and case suggestions marked for review by the checker. Before offering
/// a replacement, recheck the plan with [`retain_postcondition_safe_fix_closure`]
/// and use only a single-stage result against this same source. For unattended
/// fixes always use [`apply_verified_issue_replacements`] instead.
pub fn apply_editor_issue_replacements(text: &str, issues: CheckedIssues<'_>) -> PlannedFixes {
    let trusted = issues.trusted_fix_rule_ids();
    let same_input = issues.matches_review_input(text);
    apply_issue_replacements_with_authority(text, issues.as_slice(), |issue| {
        if !same_input {
            return None;
        }
        verified_fix_authority(issue, trusted.contains(&issue.rule_id)).or_else(|| {
            issue
                .proof
                .as_ref()?
                .matches_editor_review(text, issue.span, issue.replacement.as_deref()?)
                .then_some(FixAuthority::EditorReview)
        })
    })
}

fn apply_issue_replacements_with_authority(
    text: &str,
    issues: &[Issue],
    mut authority_for: impl FnMut(&Issue) -> Option<FixAuthority>,
) -> PlannedFixes {
    let mut candidates = Vec::new();
    let mut skipped = Vec::new();

    for issue in issues {
        let Some(replacement) = issue.replacement.as_ref() else {
            skipped.push(skipped_fix(issue, FixSkipReason::MissingReplacement));
            continue;
        };
        let Some(authority) = authority_for(issue) else {
            skipped.push(skipped_fix(issue, FixSkipReason::InsufficientConfidence));
            continue;
        };
        let Some(range) = ValidatedTextRange::new(text, issue.span) else {
            skipped.push(skipped_fix(issue, FixSkipReason::InvalidSpan));
            continue;
        };
        if range.slice() == replacement {
            skipped.push(skipped_fix(issue, FixSkipReason::NoOp));
            continue;
        }
        candidates.push(CandidateFix {
            rule_id: issue.rule_id.clone(),
            range,
            replacement: replacement.clone(),
            authority,
        });
    }

    candidates.sort_by(|left, right| {
        (
            left.range.start(),
            left.range.end(),
            &left.replacement,
            &left.rule_id,
        )
            .cmp(&(
                right.range.start(),
                right.range.end(),
                &right.replacement,
                &right.rule_id,
            ))
    });
    candidates = remove_duplicate_candidates(candidates, &mut skipped);
    let accepted = resolve_overlap_components(candidates, &mut skipped);

    let mut fixed = text.to_owned();
    for candidate in accepted.iter().rev() {
        fixed.replace_range(
            candidate.range.start()..candidate.range.end(),
            &candidate.replacement,
        );
    }

    let applied = accepted
        .into_iter()
        .map(|candidate| AppliedFix {
            rule_id: candidate.rule_id,
            span: candidate.range.span(),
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

    PlannedFixes(FixBatch {
        text: fixed,
        applied,
        skipped,
    })
}

include!("fix/postconditions.rs");
include!("fix/closure.rs");

fn verified_fix_authority(issue: &Issue, trusted_rule_policy: bool) -> Option<FixAuthority> {
    // A review-only proof vetoes even an otherwise trusted rule. Merely
    // returning None from actionable() would allow the policy fallback.
    if issue
        .proof
        .as_ref()
        .is_some_and(crate::syntax::DiagnosticProof::is_review_only)
    {
        return None;
    }
    if let Some(actionable) = issue
        .proof
        .as_ref()
        .and_then(crate::syntax::DiagnosticProof::actionable)
    {
        return Some(FixAuthority::ActionableProof(actionable.kind()));
    }

    trusted_rule_policy.then_some(FixAuthority::TrustedRulePolicy)
}

include!("fix/overlap.rs");

fn skipped_fix(issue: &Issue, reason: FixSkipReason) -> SkippedFix {
    SkippedFix {
        rule_id: issue.rule_id.clone(),
        span: issue.span,
        reason,
    }
}

#[cfg(test)]
mod tests {
    include!("fix/tests_support.rs");
    include!("fix/tests_planning.rs");
    include!("fix/tests_overlap.rs");
    include!("fix/tests_overlap_staging.rs");
    include!("fix/tests_government_overlap.rs");
    include!("fix/tests_postconditions.rs");
}
