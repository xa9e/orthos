struct ClauseCoordinationSource<'b, 'a> {
    text: &'b str,
    tokens: &'b [Token<'a>],
    ambiguity: &'b AmbiguityModel<'a>,
    predicate_cores: &'b [PredicateCore<'a>],
    clause_cores: &'b [ClauseCore<'a>],
    clause_dependencies: &'b ClauseDependencyGraph<'a>,
    prepositional_scopes: &'b [PrepositionalScopeGroup<'a>],
    introductory_constructions: &'b [IntroductoryConstruction<'a>],
    islands: &'b SyntacticIslandMap,
}

fn clause_coordination_links_from_facts<'a>(
    source: ClauseCoordinationSource<'_, 'a>,
    sentences: &[SentenceSpan],
) -> Vec<ClauseCoordinationLink<'a>> {
    let mut out = Vec::new();
    for &sentence in sentences {
        let sentence_link_start = out.len();
        let first = source.tokens.partition_point(|token| token.span.start < sentence.start);
        for (conjunction_index, conjunction) in source.tokens.iter().enumerate().skip(first)
            .take_while(|(_, token)| token.span.start < sentence.end).filter(|(_, token)| {
            token.kind == TokenKind::Word
                && sentence.contains(token.span.start)
                && is_clause_coordination_conjunction(token.text)
        }) {
            if let Some(mut link) = build_clause_coordination_link(
                out.len(),
                sentence,
                conjunction_index,
                conjunction,
                &source,
                &out[sentence_link_start..],
            ) {
                link.id = out.len();
                out.push(link);
            }
        }
    }
    out
}

fn build_clause_coordination_link<'a>(
    id: usize,
    sentence: SentenceSpan,
    conjunction_index: usize,
    conjunction: &Token<'a>,
    source: &ClauseCoordinationSource<'_, 'a>,
    previous_links: &[ClauseCoordinationLink<'a>],
) -> Option<ClauseCoordinationLink<'a>> {
    let tokens = source.tokens;
    let ambiguity = source.ambiguity;
    let predicate_cores = source.predicate_cores;
    let clause_cores = source.clause_cores;
    let left = predicate_cores
        .iter()
        .filter(|core| core.is_actionable() && core.predicate.token.span.end <= conjunction.span.start)
        .filter(|core| sentence.contains(core.predicate.token.span.start))
        .max_by_key(|core| core.predicate.token.span.end)?;
    let right = predicate_cores
        .iter()
        .filter(|core| core.is_actionable() && conjunction.span.end <= core.predicate.token.span.start)
        .filter(|core| sentence.contains(core.predicate.token.span.start))
        .min_by_key(|core| core.predicate.token.span.start)?;

    let mut blockers = Vec::new();
    if left.island_id != right.island_id
        || source
            .islands
            .island_for_token(conjunction_index)
            .is_none_or(|island| island.id != left.island_id)
    {
        blockers.push(ClauseCoordinationBlocker::CrossIsland);
    }
    // A conjunction inside a nominal phrase must not acquire a distant
    // predicate across the proven start of a subordinate clause.
    if source.clause_dependencies.links().iter().any(|dependency| {
        dependency.is_actionable()
            && dependency.resolution == ClauseDependencyResolution::Direct
            && conjunction.span.end <= dependency.marker.span.start
            && dependency.marker.span.end <= right.predicate.token.span.start
            && dependency.parent_predicate.as_ref().is_some_and(|parent| {
                parent.token_index == left.predicate.token_index
            })
            && dependency.dependent_predicate.as_ref().is_some_and(|dependent| {
                dependent.token_index == right.predicate.token_index
            })
    }) {
        blockers.push(ClauseCoordinationBlocker::InterveningSubordinateBoundary);
    }
    let (comma_span, other_separator, separator_gap) =
        separator_before_conjunction(tokens, conjunction_index);
    if other_separator {
        blockers.push(ClauseCoordinationBlocker::NonCommaSeparator);
    }

    let left_core = clause_core_for_predicate(clause_cores, left.predicate.token_index);
    let right_core = clause_core_for_predicate(clause_cores, right.predicate.token_index);
    let sentence_start_index = tokens
        .iter()
        .position(|token| sentence.start <= token.span.start)
        .unwrap_or(0);
    let inherited_left_subject = previous_links
        .iter()
        .rev()
        .find(|previous| {
            previous.is_actionable()
                && previous.right_predicate.token_index == left.predicate.token_index
        })
        .and_then(|previous| {
            previous
                .right_subject
                .as_ref()
                .or(previous.shared_subject.as_ref())
        })
        .cloned();
    let left_subject_inherited = left_core.is_none() && inherited_left_subject.is_some();
    let left_subject = left_core
        .map(|core| core.subject.clone())
        .or(inherited_left_subject)
        .or_else(|| {
            local_preposed_subject(
                tokens,
                ambiguity,
                sentence_start_index,
                left,
            )
        });
    let right_subject = right_core
        .map(|core| core.subject.clone())
        .or_else(|| {
            local_preposed_subject(
                tokens,
                ambiguity,
                conjunction_index + 1,
                right,
            )
        });
    let shared_subject = if left_core.is_some_and(|core| {
        core.source == ClauseCoreSource::CoordinatedSubjectPredicateAgreement
    }) {
        None
    } else {
        infer_shared_subject(
            tokens,
            ambiguity,
            conjunction_index,
            left_subject.as_ref(),
            right_subject.as_ref(),
            right,
        )
    };
    let common_element = infer_common_initial_element(
        sentence,
        conjunction_index,
        source,
        left,
        right,
        left_subject.as_ref(),
        right_subject.as_ref(),
    )
    .filter(|_| {
        !right_has_own_initial_modifier(
            conjunction_index,
            source,
            right,
            right_subject.as_ref(),
        )
    });

    let kind = if shared_subject.is_some() {
        ClauseCoordinationKind::SharedSubjectPredicates
    } else if common_element.is_some() {
        ClauseCoordinationKind::CommonInitialElement
    } else if left_subject
        .as_ref()
        .zip(right_subject.as_ref())
        .is_some_and(|(left, right)| left.token_index != right.token_index)
    {
        ClauseCoordinationKind::IndependentClauses
    } else {
        blockers.push(ClauseCoordinationBlocker::UnresolvedClauseRoles);
        ClauseCoordinationKind::Unresolved
    };
    if kind == ClauseCoordinationKind::IndependentClauses
        && comma_span.is_none()
        && !other_separator
        && possible_homogeneous_conditional(source, left, right, conjunction)
    {
        blockers.push(ClauseCoordinationBlocker::PossibleHomogeneousSubordinate);
    }
    blockers.sort_unstable();
    blockers.dedup();
    let confidence = if kind == ClauseCoordinationKind::Unresolved {
        SyntaxConfidence::Weak
    } else {
        SyntaxConfidence::Strong
    };

    Some(ClauseCoordinationLink {
        id,
        conjunction: conjunction.clone(),
        left_predicate: left.predicate.clone(),
        right_predicate: right.predicate.clone(),
        left_subject,
        right_subject,
        shared_subject,
        left_subject_inherited,
        common_element,
        comma_span,
        separator_gap,
        kind,
        confidence,
        blockers,
    })
}

fn clause_core_for_predicate<'b, 'a>(
    cores: &'b [ClauseCore<'a>],
    predicate_index: crate::analysis::TokenIndex,
) -> Option<&'b ClauseCore<'a>> {
    cores
        .iter()
        .find(|core| core.predicate.token_index == predicate_index && core.is_actionable())
}

// Without a repeated marker, the second clause may continue the condition
// rather than coordinate with the main clause. This is a reason to abstain
// from inserting a comma, not proof of a dependency or an unnecessary comma.
fn possible_homogeneous_conditional(
    source: &ClauseCoordinationSource<'_, '_>,
    left: &PredicateCore<'_>,
    right: &PredicateCore<'_>,
    conjunction: &Token<'_>,
) -> bool {
    if !matches!(lower_ru(conjunction.text).as_str(), "и" | "или" | "либо")
        || !predicates_have_parallel_finite_profile(left, right)
        || source.tokens[left.predicate.token_index.get() + 1..right.predicate.token_index.get()]
            .iter()
            .any(|token| token.kind == TokenKind::Punctuation && matches!(token.text, "," | ";" | ":" | "—" | "–"))
    {
        return false;
    }
    let dependencies = source.clause_dependencies.links();
    dependencies.iter().any(|dependency| {
        dependency.is_actionable()
            && dependency.order == ClauseDependencyOrder::ParentBeforeDependent
            && dependency.resolution == ClauseDependencyResolution::Direct
            && dependency.marker.canonical == "если"
            && dependency.dependent_predicate.as_ref().is_some_and(|dependent| {
                dependent.token_index == left.predicate.token_index
            })
    }) && !dependencies.iter().any(|dependency| {
        left.predicate.token.span.end <= dependency.marker.span.start
            && dependency.marker.span.end <= right.predicate.token.span.start
    })
}
