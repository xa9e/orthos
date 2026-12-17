fn consolidate_equivalent_issues(issues: &mut Vec<Issue>) -> BTreeMap<crate::corpus::RuleId, usize> {
    issues.sort_by_key(|issue| (issue.span.start, issue.span.end, issue.rule_id.clone()));

    let mut consolidated_by_rule = BTreeMap::new();
    // Both lists are sorted by start. A phrase or contextual construction
    // can cover only part of a generic spelling proposal: same-span dedup
    // alone would leave conflicting alternatives in the editor. Count the
    // loser before normal consolidation so debug and timing rows agree.
    let fallback = |issue: &Issue| issue.proof.as_ref()
        .is_some_and(crate::syntax::DiagnosticProof::is_fallback_review);
    if issues.iter().any(fallback) {
        let blockers = issues.iter()
            .filter(|i| !fallback(i) && i.replacement.is_some() && i.span.start < i.span.end)
            .map(|i| i.span)
            .collect::<Vec<_>>();
        let mut next = blockers.iter().peekable();
        issues.retain(|issue| {
            if !fallback(issue) {
                return true;
            }
            while next.peek().is_some_and(|span| span.end <= issue.span.start) {
                next.next();
            }
            if next.peek().is_some_and(|span| span.start < issue.span.end) {
                *consolidated_by_rule.entry(issue.rule_id.clone()).or_insert(0) += 1;
                return false;
            }
            true
        });
    }
    let mut retained: Vec<Issue> = Vec::with_capacity(issues.len());
    let mut same_span_start = 0usize;

    for issue in issues.drain(..) {
        if retained
            .get(same_span_start)
            .is_some_and(|first| first.span != issue.span)
        {
            same_span_start = retained.len();
        }

        let duplicate = retained[same_span_start..]
            .iter()
            .position(|existing| equivalent_diagnostic(existing, &issue))
            .map(|relative| same_span_start + relative);
        let Some(index) = duplicate else {
            retained.push(issue);
            continue;
        };

        if issue_preference(&issue) > issue_preference(&retained[index]) {
            *consolidated_by_rule
                .entry(retained[index].rule_id.clone())
                .or_insert(0) += 1;
            retained[index] = issue;
        } else {
            *consolidated_by_rule.entry(issue.rule_id.clone()).or_insert(0) += 1;
        }
    }

    *issues = retained;
    consolidated_by_rule
}

fn equivalent_diagnostic(left: &Issue, right: &Issue) -> bool {
    if left.span != right.span {
        return false;
    }
    if equivalent_replacements(left, right) {
        return true;
    }

    same_proven_conflict(left, right)
        && (left.replacement.is_none() || right.replacement.is_none())
}

fn equivalent_replacements(left: &Issue, right: &Issue) -> bool {
    match (&left.replacement, &right.replacement) {
        (Some(left), Some(right)) => normalized_replacement(left) == normalized_replacement(right),
        _ => false,
    }
}

fn normalized_replacement(value: &str) -> String {
    lower_ru(value.trim()).replace('ё', "е")
}

fn same_proven_conflict(left: &Issue, right: &Issue) -> bool {
    let (Some(left_proof), Some(right_proof)) = (&left.proof, &right.proof) else {
        return false;
    };
    let (Some(left_conflict), Some(right_conflict)) = (left_proof.conflict(), right_proof.conflict())
    else {
        return false;
    };
    left_proof.kind() == right_proof.kind() && left_conflict == right_conflict
}

fn issue_preference(issue: &Issue) -> (u8, u8, u8, u8) {
    (
        u8::from(issue.replacement.is_some()),
        u8::from(issue.proof.as_ref().and_then(|proof| proof.conflict()).is_some()),
        proof_confidence_score(issue),
        severity_score(issue.severity),
    )
}

fn proof_confidence_score(issue: &Issue) -> u8 {
    match issue.proof.as_ref().map(|proof| proof.confidence()) {
        Some(crate::syntax::ProofConfidence::Certain) => 4,
        Some(crate::syntax::ProofConfidence::Strong) => 3,
        Some(crate::syntax::ProofConfidence::Weak) => 2,
        Some(crate::syntax::ProofConfidence::Ambiguous) => 1,
        None => 0,
    }
}

fn severity_score(severity: Severity) -> u8 {
    match severity {
        Severity::Error => 3,
        Severity::Warning => 2,
        Severity::Info => 1,
    }
}
