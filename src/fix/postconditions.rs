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
    initial: PlannedFixes,
    mut check: impl FnMut(&str) -> anyhow::Result<Vec<Issue>>,
) -> anyhow::Result<PostconditionSafeFixes> {
    let FixBatch {
        text: planned_text,
        applied: planned_applied,
        skipped: planned_skipped,
    } = initial.0;
    if planned_applied.is_empty() {
        return Ok(PostconditionSafeFixes(FixBatch {
            text: planned_text,
            applied: planned_applied,
            skipped: planned_skipped,
        }));
    }

    let baseline_counts = issue_counts_by_rule(baseline_issues);
    let all_trial_issues = check(&planned_text)?;
    if fix_postconditions_hold(&baseline_counts, &all_trial_issues, &planned_applied) {
        return Ok(PostconditionSafeFixes(FixBatch {
            text: planned_text,
            applied: planned_applied,
            skipped: planned_skipped,
        }));
    }

    let mut skipped = planned_skipped;
    if planned_applied.len() == 1 {
        let candidate = planned_applied.into_iter().next().expect("one planned fix");
        skipped.push(SkippedFix {
            rule_id: candidate.rule_id,
            span: candidate.span,
            reason: FixSkipReason::PostconditionFailed,
        });
        return Ok(PostconditionSafeFixes(FixBatch {
            text: text.to_owned(),
            applied: Vec::new(),
            skipped,
        }));
    }

    let mut accepted = Vec::with_capacity(planned_applied.len());
    for candidate in planned_applied {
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
    Ok(PostconditionSafeFixes(FixBatch {
        text: apply_applied_fixes(text, &accepted),
        applied: accepted,
        skipped,
    }))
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
