const MAX_FIX_CLOSURE_STAGES: usize = 4;

/// Close a verified fix plan across a bounded number of freshly checked stages.
///
/// The initial plan is still produced from [`CheckedIssues`]. Every later plan
/// is produced from a fresh [`CheckResult`], so proof/trusted-rule authority is
/// re-established at each transition rather than carried across changed text.
/// The old single-stage API remains available for callers that require all
/// postconditions to hold after every individual source-document batch.
pub fn retain_postcondition_safe_fix_closure(
    text: &str,
    baseline: &crate::CheckResult,
    initial: PlannedFixes,
    mut check: impl FnMut(&str) -> anyhow::Result<crate::CheckResult>,
) -> anyhow::Result<PostconditionSafeFixClosure> {
    let original_counts = issue_counts_by_rule(baseline.issues());
    let original_plan = initial.clone();
    let initial_required = initial.0.applied.clone();
    let original_skipped = initial.0.skipped.clone();
    let terminal_required_decreases = closure_terminal_required_decreases(
        &initial_required,
        &original_skipped,
    );

    if initial_required.is_empty() {
        return Ok(PostconditionSafeFixClosure {
            text: initial.0.text,
            stages: Vec::new(),
            skipped: original_skipped,
        });
    }

    let mut current_source = text.to_owned();
    let mut stage_baseline_issues = baseline.issues().to_vec();
    let mut current_plan = initial;
    let mut stages = Vec::new();
    let mut seen_texts = HashSet::from([current_source.clone()]);

    for _ in 0..MAX_FIX_CLOSURE_STAGES {
        let FixBatch {
            text: stage_result,
            applied: stage_applied,
            skipped: _,
        } = current_plan.0;
        if stage_applied.is_empty()
            || stage_result == current_source
            || !seen_texts.insert(stage_result.clone())
        {
            break;
        }

        let checked = check(&stage_result)?;
        if !originating_rules_decrease(
            &stage_baseline_issues,
            checked.issues(),
            &stage_applied,
        ) {
            break;
        }

        stages.push(FixClosureStage {
            source_text: current_source.clone(),
            result_text: stage_result.clone(),
            applied: stage_applied,
        });

        if closure_terminal_postconditions_hold(
            &original_counts,
            checked.issues(),
            &terminal_required_decreases,
        ) {
            return Ok(PostconditionSafeFixClosure {
                text: stage_result,
                stages,
                skipped: original_skipped,
            });
        }

        current_source = stage_result;
        stage_baseline_issues = checked.issues().to_vec();
        current_plan = apply_verified_issue_replacements(&current_source, checked.checked_issues());
    }

    // The closure did not reach a globally safe terminal state. Preserve the
    // established single-stage behaviour rather than exporting a partial chain.
    let fallback = retain_postcondition_safe_fixes(
        text,
        baseline.issues(),
        original_plan,
        |candidate| Ok(check(candidate)?.into_issues()),
    )?;
    Ok(postcondition_safe_fixes_into_closure(text, fallback))
}

fn closure_terminal_required_decreases(
    applied: &[AppliedFix],
    skipped: &[SkippedFix],
) -> HashMap<String, usize> {
    let mut required = HashMap::<String, usize>::new();
    for fix in applied {
        *required.entry(fix.rule_id.to_string()).or_insert(0) += 1;
    }
    for skip in skipped.iter().filter(|skip| skip.reason == FixSkipReason::Overlap) {
        let belongs_to_applied_component = applied
            .iter()
            .any(|fix| spans_intersect(fix.span, skip.span));
        if belongs_to_applied_component {
            *required.entry(skip.rule_id.to_string()).or_insert(0) += 1;
        }
    }
    required
}

fn closure_terminal_postconditions_hold(
    baseline_counts: &HashMap<&str, usize>,
    trial_issues: &[Issue],
    required_decreases: &HashMap<String, usize>,
) -> bool {
    let trial_counts = issue_counts_by_rule(trial_issues);
    if required_decreases.iter().any(|(rule_id, required)| {
        baseline_counts
            .get(rule_id.as_str())
            .copied()
            .unwrap_or(0)
            < *required
    }) {
        return false;
    }

    for (rule_id, trial_count) in &trial_counts {
        let baseline_count = baseline_counts.get(rule_id).copied().unwrap_or(0);
        let required = required_decreases.get(*rule_id).copied().unwrap_or(0);
        if *trial_count > baseline_count.saturating_sub(required) {
            return false;
        }
    }
    required_decreases.iter().all(|(rule_id, required)| {
        let baseline_count = baseline_counts
            .get(rule_id.as_str())
            .copied()
            .unwrap_or(0);
        let trial_count = trial_counts.get(rule_id.as_str()).copied().unwrap_or(0);
        trial_count <= baseline_count.saturating_sub(*required)
    })
}

fn spans_intersect(left: Span, right: Span) -> bool {
    left.start < right.end && right.start < left.end
}

fn originating_rules_decrease(
    baseline_issues: &[Issue],
    trial_issues: &[Issue],
    applied: &[AppliedFix],
) -> bool {
    let baseline_counts = issue_counts_by_rule(baseline_issues);
    let trial_counts = issue_counts_by_rule(trial_issues);
    let mut required_decreases = HashMap::<&str, usize>::new();
    for fix in applied {
        *required_decreases.entry(fix.rule_id.as_str()).or_insert(0) += 1;
    }
    !required_decreases.iter().any(|(rule_id, required)| {
        let baseline = baseline_counts.get(rule_id).copied().unwrap_or(0);
        let trial = trial_counts.get(rule_id).copied().unwrap_or(0);
        baseline < *required || trial > baseline.saturating_sub(*required)
    })
}

fn postcondition_safe_fixes_into_closure(
    source_text: &str,
    safe: PostconditionSafeFixes,
) -> PostconditionSafeFixClosure {
    let FixBatch {
        text,
        applied,
        skipped,
    } = safe.0;
    let stages = if applied.is_empty() {
        Vec::new()
    } else {
        vec![FixClosureStage {
            source_text: source_text.to_owned(),
            result_text: text.clone(),
            applied,
        }]
    };
    PostconditionSafeFixClosure {
        text,
        stages,
        skipped,
    }
}
