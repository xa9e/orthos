struct CoordinationSeriesSource<'b, 'a> {
    text: &'b str,
    tokens: &'b [Token<'a>],
    ambiguity: &'b AmbiguityModel<'a>,
    groups: &'b [CoordinationGroup<'a>],
    predicate_cores: &'b [PredicateCore<'a>],
    islands: &'b SyntacticIslandMap,
}

fn coordination_series_from_facts<'a>(
    source: CoordinationSeriesSource<'_, 'a>,
) -> Vec<CoordinationSeries<'a>> {
    let mut out = Vec::new();
    for group in source.groups.iter().filter(|group| group.is_actionable()) {
        let Some(series) = repeated_conjunction_series(out.len(), group, &source) else {
            continue;
        };
        out.push(series);
    }
    out
}

fn repeated_conjunction_series<'a>(
    id: usize,
    group: &CoordinationGroup<'a>,
    source: &CoordinationSeriesSource<'_, 'a>,
) -> Option<CoordinationSeries<'a>> {
    let text = source.text;
    let tokens = source.tokens;
    let repeated = group
        .connectors
        .iter()
        .filter(|connector| connector.kind == CoordinationConnectorKind::RepeatedConjunction)
        .collect::<Vec<_>>();
    let first_repeated = *repeated.first()?;
    let conjunction = lower_ru(first_repeated.token.text);
    let leading_index = previous_non_ws_index(tokens, group.start_token())?;
    let leading = &tokens[leading_index];

    let mut blockers = Vec::new();
    if leading.kind != TokenKind::Word
        || !is_coordination_conjunction(leading.text)
        || lower_ru(leading.text) != conjunction
    {
        blockers.push(CoordinationSeriesBlocker::MissingLeadingConjunction);
    }
    if repeated
        .iter()
        .any(|connector| lower_ru(connector.token.text) != conjunction)
    {
        blockers.push(CoordinationSeriesBlocker::ConnectorMismatch);
    }
    let role = match group.kind {
        CoordinationGroupKind::NominalSubject => CoordinationSeriesRole::Nominal,
        CoordinationGroupKind::ModifierSeries => CoordinationSeriesRole::Modifier,
        CoordinationGroupKind::PredicateSeries => CoordinationSeriesRole::Predicate,
        CoordinationGroupKind::Unknown => {
            blockers.push(CoordinationSeriesBlocker::UnsupportedGroupKind);
            CoordinationSeriesRole::Nominal
        }
    };
    let (context_kind, context_head, governed_case) = series_role_context(
        source,
        leading_index,
        group,
        role,
        &mut blockers,
    );
    if group.members.len() == 2
        && is_phraseological_repeated_pair(
            &morph_lookup_key(&conjunction),
            &morph_lookup_key(group.members[0].token.text),
            &morph_lookup_key(group.members[1].token.text),
        )
    {
        blockers.push(CoordinationSeriesBlocker::PhraseologicalPair);
    }

    let mut missing_comma_gaps = Vec::new();
    let mut existing_comma_spans = Vec::new();
    for (index, connector) in group.connectors.iter().enumerate() {
        if connector.kind != CoordinationConnectorKind::RepeatedConjunction
            || lower_ru(connector.token.text) != conjunction
        {
            continue;
        }
        if let Some(comma) = connector.preceding_comma_span {
            existing_comma_spans.push(comma);
            continue;
        }
        let Some(previous_member) = group.members.get(index) else {
            blockers.push(CoordinationSeriesBlocker::UnsafeSeparatorGap);
            continue;
        };
        let gap = Span::new(previous_member.token.span.end, connector.token.span.start);
        let safe_gap = gap.start < gap.end
            && text
                .get(gap.start..gap.end)
                .is_some_and(|surface| !surface.contains(['\n', '\r']) && surface.chars().all(char::is_whitespace));
        if safe_gap {
            missing_comma_gaps.push(gap);
        } else {
            blockers.push(CoordinationSeriesBlocker::UnsafeSeparatorGap);
        }
    }
    blockers.sort_unstable();
    blockers.dedup();
    let confidence = if blockers.is_empty() {
        group.confidence
    } else {
        SyntaxConfidence::Ambiguous
    };

    Some(CoordinationSeries {
        id,
        kind: CoordinationSeriesKind::RepeatedConjunction,
        role,
        group_id: group.id,
        conjunction,
        leading_conjunction: leading.clone(),
        context_kind,
        context_head,
        governed_case,
        members: group.members.clone(),
        connectors: group.connectors.clone(),
        missing_comma_gaps,
        existing_comma_spans,
        confidence,
        blockers,
    })
}


fn series_role_context<'a>(
    source: &CoordinationSeriesSource<'_, 'a>,
    leading_index: usize,
    group: &CoordinationGroup<'a>,
    role: CoordinationSeriesRole,
    blockers: &mut Vec<CoordinationSeriesBlocker>,
) -> (
    Option<CoordinationSeriesContextKind>,
    Option<CoordinationHeadContext<'a>>,
    Option<crate::morph::Case>,
) {
    match role {
        CoordinationSeriesRole::Modifier => {
            let Some(head) = group.head_context.clone() else {
                blockers.push(CoordinationSeriesBlocker::MissingRoleContext);
                return (None, None, None);
            };
            (Some(CoordinationSeriesContextKind::ModifierHead), Some(head), None)
        }
        CoordinationSeriesRole::Predicate => predicate_series_context(
            source,
            leading_index,
            group,
            blockers,
        ),
        CoordinationSeriesRole::Nominal => nominal_series_context(
            source.tokens,
            source.ambiguity,
            leading_index,
            group,
            blockers,
        ),
    }
}

fn nominal_series_context<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    leading_index: usize,
    group: &CoordinationGroup<'a>,
    blockers: &mut Vec<CoordinationSeriesBlocker>,
) -> (
    Option<CoordinationSeriesContextKind>,
    Option<CoordinationHeadContext<'a>>,
    Option<crate::morph::Case>,
) {
    if let Some(head) = group.head_context.as_ref().filter(|head| {
        group.shared_cases.contains(&crate::morph::Case::Nominative)
            && head.analyses.iter().any(|analysis| {
                analysis.supports_subject_predicate_agreement()
                    && analysis.features.number == Some(crate::morph::Number::Plural)
            })
    }) {
        return (
            Some(CoordinationSeriesContextKind::SubjectPredicate),
            Some(head.clone()),
            Some(crate::morph::Case::Nominative),
        );
    }

    let Some(governor_index) = previous_non_ws_index(tokens, leading_index) else {
        blockers.push(CoordinationSeriesBlocker::MissingRoleContext);
        return (None, None, None);
    };
    let governor = &tokens[governor_index];
    if governor.kind != TokenKind::Word {
        blockers.push(CoordinationSeriesBlocker::MissingRoleContext);
        return (None, None, None);
    }
    let analyses = ambiguity
        .analyses_for_token(crate::analysis::TokenIndex::new(governor_index))
        .to_vec();
    let entries = direct_entries_for_verb_governor(
        governor.text,
        &analyses,
        &SYNTAX_VERB_GOVERNMENT,
    );
    if entries.is_empty() {
        blockers.push(CoordinationSeriesBlocker::MissingRoleContext);
        return (None, None, None);
    }
    let governed_case = group.shared_cases.iter().copied().find(|case| {
        entries.iter().any(|entry| entry.allowed_cases.contains(case))
    });
    let Some(governed_case) = governed_case else {
        blockers.push(CoordinationSeriesBlocker::GovernmentCaseMismatch);
        return (None, None, None);
    };
    (
        Some(CoordinationSeriesContextKind::VerbGovernment),
        Some(CoordinationHeadContext {
            token_index: crate::analysis::TokenIndex::new(governor_index),
            token: governor.clone(),
            analyses,
        }),
        Some(governed_case),
    )
}
