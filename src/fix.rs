use crate::{Issue, Span};
use serde::{Deserialize, Serialize};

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
    InvalidSpan,
    NoOp,
    Duplicate,
    Overlap,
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
    let mut candidates = Vec::new();
    let mut skipped = Vec::new();

    for issue in issues {
        let Some(replacement) = issue.replacement.as_ref() else {
            skipped.push(skipped_fix(issue, FixSkipReason::MissingReplacement));
            continue;
        };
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
