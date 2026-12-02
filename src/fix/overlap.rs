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
/// Dominance relations are modeled explicitly:
/// - a proven comma-plus-space edit may subsume normalization of the exact
///   same run of ASCII spaces; no other competing edit is allowed;
///
/// - a whole-group government correction may dominate nested agreement fixes
///   that it already repairs;
/// - the bounded nominal-group modifier rule may select its one outer
///   actionable agreement edit before nested edits of the exact same rule;
/// - a unique outer fix may run before nested fixes when its replacement is
///   byte-for-byte identical to the source through every nested span. This
///   proves the outer edit cannot consume or rewrite the nested source text;
///   the fix closure then re-checks and applies any still-valid nested edit in
///   a fresh coordinate space.
///
/// Partial overlaps, competing outer edits, and replacements that rewrite a
/// nested span remain rejected in full.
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
        } else if let Some(dominant_index) = dominant_punctuation_spacing_fix(component)
            .or_else(|| dominant_government_fix(component))
            .or_else(|| dominant_prepositional_verb_government_fix(component))
            .or_else(|| dominant_nested_modifier_agreement_fix(component))
            .or_else(|| dominant_prefix_preserving_outer_fix(component))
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

/// Both edits establish exactly one following space. The punctuation proof
/// additionally establishes the missing comma, so its replacement subsumes
/// the whitespace-only edit without changing either edit's intended scope.
fn dominant_punctuation_spacing_fix(component: &[CandidateFix<'_>]) -> Option<usize> {
    if component.len() != 2 {
        return None;
    }
    for (index, punctuation) in component.iter().enumerate() {
        let spacing = &component[1 - index];
        let source = punctuation.range.slice();
        if punctuation.authority == FixAuthority::ActionableProof(
            crate::syntax::DiagnosticProofKind::PunctuationConflict,
        )
            && punctuation.replacement == ", "
            && spacing.rule_id.as_str() == "ru.typography.multiple_spaces"
            && spacing.replacement == " "
            && spacing.range.span() == punctuation.range.span()
            && source.len() >= 2
            && source.bytes().all(|byte| byte == b' ')
        {
            return Some(index);
        }
    }
    None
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
        if candidate.rule_id.as_str() == "ru.grammar.numeral_noun_agreement" {
            return candidate.authority == FixAuthority::ActionableProof(
                crate::syntax::DiagnosticProofKind::QuantityConflict,
            ) && nested_edit_has_identical_result(outer, candidate);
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


/// Compare the complete resulting outer text, not just a common suffix.
/// Both proof-backed edits must make exactly the same change.
fn nested_edit_has_identical_result(outer: &CandidateFix<'_>, inner: &CandidateFix<'_>) -> bool {
    if !span_strictly_contains(outer.range.span(), inner.range.span()) {
        return false;
    }
    let source = outer.range.slice();
    let start = inner.range.start() - outer.range.start();
    let end = inner.range.end() - outer.range.start();
    let (Some(prefix), Some(suffix)) = (source.get(..start), source.get(end..)) else {
        return false;
    };
    outer.replacement.strip_prefix(prefix)
        .and_then(|rest| rest.strip_suffix(suffix))
        .is_some_and(|middle| middle == inner.replacement)
}

fn dominant_prefix_preserving_outer_fix(component: &[CandidateFix<'_>]) -> Option<usize> {
    let outer_indices = component
        .iter()
        .enumerate()
        .filter_map(|(index, outer)| {
            component
                .iter()
                .enumerate()
                .all(|(other_index, other)| {
                    other_index == index
                        || span_strictly_contains(outer.range.span(), other.range.span())
                })
                .then_some(index)
        })
        .collect::<Vec<_>>();
    if outer_indices.len() != 1 {
        return None;
    }

    let outer_index = outer_indices[0];
    let outer = &component[outer_index];
    let source = outer.range.slice();
    let preserves_all_nested_prefixes = component
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != outer_index)
        .all(|(_, inner)| {
            let relative_end = inner.range.end().checked_sub(outer.range.start());
            relative_end.is_some_and(|end| {
                source.get(..end).is_some_and(|source_prefix| {
                    outer
                        .replacement
                        .get(..end)
                        .is_some_and(|replacement_prefix| replacement_prefix == source_prefix)
                })
            })
        });
    preserves_all_nested_prefixes.then_some(outer_index)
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
