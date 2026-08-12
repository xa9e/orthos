fn remove_duplicate_candidates<'text>(
    candidates: Vec<CandidateFix<'text>>,
    skipped: &mut Vec<SkippedFix>,
) -> Vec<CandidateFix<'text>> {
    let mut unique: Vec<CandidateFix<'_>> = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        if unique.last().is_some_and(|previous| {
            previous.range.span() == candidate.range.span() && previous.replacement == candidate.replacement
        }) {
            skipped.push(SkippedFix {
                rule_id: candidate.rule_id,
                span: candidate.range.span(),
                reason: FixSkipReason::Duplicate,
            });
        } else {
            unique.push(candidate);
        }
    }
    unique
}

/// Resolve overlap components conservatively.
///
/// Two dominance relations are modeled explicitly:
///
/// - a whole-group government correction may dominate nested agreement fixes
///   that it already repairs;
/// - the bounded nominal-group modifier rule may select its one outer
///   actionable agreement edit before nested edits of the exact same rule.
///   The outer edit changes one modifier only; a fresh checker/fix-closure
///   stage is responsible for any remaining nested conflict.
///
/// All other overlap components remain rejected in full.
fn resolve_overlap_components<'text>(
    candidates: Vec<CandidateFix<'text>>,
    skipped: &mut Vec<SkippedFix>,
) -> Vec<CandidateFix<'text>> {
    let mut accepted = Vec::with_capacity(candidates.len());
    let mut component_start = 0usize;

    while component_start < candidates.len() {
        let mut component_end = component_start + 1;
        let mut furthest_end = candidates[component_start].range.end();
        while component_end < candidates.len()
            && spans_overlap_component(&candidates[component_end], furthest_end)
        {
            furthest_end = furthest_end.max(candidates[component_end].range.end());
            component_end += 1;
        }

        let component = &candidates[component_start..component_end];
        if component.len() == 1 {
            accepted.push(component[0].clone());
        } else if let Some(dominant_index) = dominant_government_fix(component)
            .or_else(|| dominant_prepositional_verb_government_fix(component))
            .or_else(|| dominant_nested_modifier_agreement_fix(component))
        {
            accepted.push(component[dominant_index].clone());
            for (index, candidate) in component.iter().enumerate() {
                if index != dominant_index {
                    skipped.push(SkippedFix {
                        rule_id: candidate.rule_id.clone(),
                        span: candidate.range.span(),
                        reason: FixSkipReason::Overlap,
                    });
                }
            }
        } else {
            for candidate in component {
                skipped.push(SkippedFix {
                    rule_id: candidate.rule_id.clone(),
                    span: candidate.range.span(),
                    reason: FixSkipReason::Overlap,
                });
            }
        }
        component_start = component_end;
    }

    accepted
}

fn dominant_government_fix(component: &[CandidateFix<'_>]) -> Option<usize> {
    let mut dominant = None;
    for (index, candidate) in component.iter().enumerate() {
        if candidate.authority
            != FixAuthority::ActionableProof(crate::syntax::DiagnosticProofKind::GovernmentConflict)
        {
            continue;
        }
        let dominates_all = component.iter().enumerate().all(|(other_index, other)| {
            other_index == index
                || (other.authority
                    == FixAuthority::ActionableProof(
                        crate::syntax::DiagnosticProofKind::AgreementConflict,
                    )
                    && span_strictly_contains(candidate.range.span(), other.range.span()))
        });
        if !dominates_all || dominant.replace(index).is_some() {
            return None;
        }
    }
    dominant
}

fn dominant_prepositional_verb_government_fix(
    component: &[CandidateFix<'_>],
) -> Option<usize> {
    const OUTER_RULE: &str = "ru.grammar.verb_government_basic";
    const INNER_RULES: [&str; 2] = [
        "ru.grammar.preposition_government_basic",
        "ru.grammar.preposition_nominal_group_government_basic",
    ];

    let outer_indices = component
        .iter()
        .enumerate()
        .filter_map(|(index, candidate)| {
            (candidate.rule_id.as_str() == OUTER_RULE
                && candidate.authority
                    == FixAuthority::ActionableProof(
                        crate::syntax::DiagnosticProofKind::GovernmentConflict,
                    ))
            .then_some(index)
        })
        .collect::<Vec<_>>();
    if outer_indices.len() != 1 {
        return None;
    }
    let outer_index = outer_indices[0];
    let outer = &component[outer_index];
    let agrees_with_outer = component.iter().enumerate().all(|(index, candidate)| {
        if index == outer_index {
            return true;
        }
        INNER_RULES.contains(&candidate.rule_id.as_str())
            && candidate.authority
                == FixAuthority::ActionableProof(
                    crate::syntax::DiagnosticProofKind::GovernmentConflict,
                )
            && span_strictly_contains(outer.range.span(), candidate.range.span())
            && outer.replacement.ends_with(&candidate.replacement)
    });
    agrees_with_outer.then_some(outer_index)
}

fn dominant_nested_modifier_agreement_fix(component: &[CandidateFix<'_>]) -> Option<usize> {
    const RULE_ID: &str = "ru.grammar.nominal_group_modifier_agreement_basic";
    if component.iter().any(|candidate| {
        candidate.rule_id.as_str() != RULE_ID
            || candidate.authority
                != FixAuthority::ActionableProof(
                    crate::syntax::DiagnosticProofKind::AgreementConflict,
                )
    }) {
        return None;
    }

    let mut dominant = None;
    for (index, candidate) in component.iter().enumerate() {
        let dominates_all = component.iter().enumerate().all(|(other_index, other)| {
            other_index == index
                || span_strictly_contains(candidate.range.span(), other.range.span())
        });
        if !dominates_all {
            continue;
        }
        if dominant.replace(index).is_some() {
            return None;
        }
    }
    dominant
}

fn span_strictly_contains(outer: Span, inner: Span) -> bool {
    outer.start <= inner.start
        && outer.end >= inner.end
        && (outer.start < inner.start || outer.end > inner.end)
}

fn spans_overlap_component(candidate: &CandidateFix<'_>, furthest_end: usize) -> bool {
    candidate.range.start() < furthest_end
        || (candidate.range.start() == furthest_end && candidate.range.start() == candidate.range.end())
}
