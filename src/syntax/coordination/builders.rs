pub fn coordination_groups_from_facts<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    islands: &SyntacticIslandMap,
) -> Vec<CoordinationGroup<'a>> {
    let mut out = Vec::new();
    for island in islands.islands() {
        collect_coordination_groups_for_island(tokens, ambiguity, island, islands, &mut out);
    }
    out.sort_by_key(|group| (group.span.start, group.span.end, group.id));
    for (id, group) in out.iter_mut().enumerate() {
        group.id = id;
    }
    out
}

fn collect_coordination_groups_for_island<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    island: &SyntacticIsland,
    islands: &SyntacticIslandMap,
    out: &mut Vec<CoordinationGroup<'a>>,
) {
    let mut idx = island.token_range.start().get();
    let end = island.token_range.end().get();

    while idx <= end {
        let Some(first_member) = next_member_token(tokens, idx, end) else { break; };
        let mut members = vec![member_for_token(tokens, ambiguity, first_member)];
        let mut connectors = Vec::new();
        let mut cursor = first_member;

        while let Some((connector, member_idx)) = next_coordination_link(tokens, cursor, end) {
            let mut candidate = member_for_token(tokens, ambiguity, member_idx);
            if !coordination_members_share_role(&members, &candidate) {
                let Some(modified_head_idx) = modified_nominal_head_after_connector(
                    tokens,
                    ambiguity,
                    member_idx,
                    end,
                ) else {
                    break;
                };
                candidate = member_for_token(tokens, ambiguity, modified_head_idx);
                if !coordination_members_share_role(&members, &candidate) {
                    break;
                }
            }
            cursor = candidate.token_index.get();
            connectors.push(connector);
            members.push(candidate);
        }

        if members.len() > 1 {
            let blockers = coordination_blockers(&members, island, islands);
            let confidence = if blockers.is_empty() {
                SyntaxConfidence::Strong
            } else {
                SyntaxConfidence::Ambiguous
            };
            let head_context = following_word_context(tokens, ambiguity, cursor, end);
            let kind = infer_coordination_kind(&members, head_context.as_ref());
            let agreement_number =
                infer_coordination_agreement_number(kind, &members, &connectors);
            let shared_cases = shared_coordination_cases(&members);
            let (last_token_index, last_token_end) = members
                .last()
                .map(|member| (member.token_index, member.token.span.end))
                .unwrap_or((members[0].token_index, members[0].token.span.end));
            let Some(token_range) = crate::analysis::TokenRange::new(
                members[0].token_index,
                last_token_index,
            ) else {
                idx = cursor.saturating_add(1);
                continue;
            };
            out.push(CoordinationGroup {
                id: out.len(),
                kind,
                span: Span::new(members[0].token.span.start, last_token_end),
                token_range,
                island_id: Some(island.id),
                members,
                connectors,
                head_context,
                agreement_number,
                shared_cases,
                confidence,
                blockers,
            });
            idx = cursor.saturating_add(1);
        } else {
            idx = first_member.saturating_add(1);
        }
    }
}

fn next_member_token(tokens: &[Token<'_>], start: usize, end: usize) -> Option<usize> {
    (start..=end).find(|idx| {
        tokens
            .get(*idx)
            .is_some_and(|token| token.kind == TokenKind::Word && !is_coordination_conjunction(token.text))
    })
}

fn modified_nominal_head_after_connector(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    modifier_index: usize,
    end: usize,
) -> Option<usize> {
    let group = nominal_group_from_start(tokens, modifier_index, 1)?;
    if !group.is_actionable() || group.end_token() > end {
        return None;
    }
    let resolved = resolve_nominal_group_roles(group, &|index| {
        ambiguity
            .analyses_for_token(crate::analysis::TokenIndex::new(index))
            .to_vec()
    })?;
    let head = resolved.head().structural().token_index.get();
    if preposition_has_local_nominal_complement(tokens, head, &|index| {
        ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index)).to_vec()
    }) {
        return None;
    }
    Some(head)
}

fn next_coordination_link<'a>(
    tokens: &[Token<'a>],
    current_member: usize,
    end: usize,
) -> Option<(CoordinationConnector<'a>, usize)> {
    let first_idx = next_non_ws_index(tokens, current_member + 1, end)?;
    let first = tokens.get(first_idx)?;
    let (connector_idx, connector_kind, preceding_comma_span, member_search_start) =
        if first.kind == TokenKind::Punctuation && first.text == "," {
            let after_comma = next_non_ws_index(tokens, first_idx + 1, end)?;
            let after = tokens.get(after_comma)?;
            if after.kind == TokenKind::Word && is_coordination_conjunction(after.text) {
                (
                    after_comma,
                    repeated_or_single_conjunction(tokens, after_comma, current_member),
                    Some(first.span),
                    after_comma + 1,
                )
            } else {
                (
                    first_idx,
                    CoordinationConnectorKind::Comma,
                    None,
                    first_idx + 1,
                )
            }
        } else if first.kind == TokenKind::Word && is_coordination_conjunction(first.text) {
            (
                first_idx,
                repeated_or_single_conjunction(tokens, first_idx, current_member),
                None,
                first_idx + 1,
            )
        } else {
            return None;
        };
    let member_idx = next_non_ws_index(tokens, member_search_start, end)?;
    let member_token = tokens.get(member_idx)?;
    (member_token.kind == TokenKind::Word && !is_coordination_conjunction(member_token.text)).then(|| {
        (
            CoordinationConnector {
                kind: connector_kind,
                token_index: crate::analysis::TokenIndex::new(connector_idx),
                token: tokens[connector_idx].clone(),
                preceding_comma_span,
            },
            member_idx,
        )
    })
}

fn repeated_or_single_conjunction(
    tokens: &[Token<'_>],
    connector_idx: usize,
    current_member: usize,
) -> CoordinationConnectorKind {
    let current = lower_ru(tokens[connector_idx].text);
    let prev_connector = previous_non_ws_index(tokens, current_member)
        .and_then(|idx| tokens.get(idx))
        .is_some_and(|token| {
            token.kind == TokenKind::Word
                && is_coordination_conjunction(token.text)
                && lower_ru(token.text) == current
        });
    if prev_connector || current == "ни" {
        CoordinationConnectorKind::RepeatedConjunction
    } else {
        CoordinationConnectorKind::SingleConjunction
    }
}

fn next_non_ws_index(tokens: &[Token<'_>], start: usize, end: usize) -> Option<usize> {
    (start..=end).find(|idx| tokens.get(*idx).is_some_and(|token| token.kind != TokenKind::Whitespace))
}

fn previous_non_ws_index(tokens: &[Token<'_>], before: usize) -> Option<usize> {
    tokens[..before]
        .iter()
        .enumerate()
        .rev()
        .find(|(_, token)| token.kind != TokenKind::Whitespace)
        .map(|(idx, _)| idx)
}

fn following_word_context<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    after: usize,
    end: usize,
) -> Option<CoordinationHeadContext<'a>> {
    let token_index = ((after + 1)..=end)
        .find(|idx| tokens.get(*idx).is_some_and(|token| token.kind == TokenKind::Word))?;
    Some(CoordinationHeadContext {
        token_index: crate::analysis::TokenIndex::new(token_index),
        token: tokens[token_index].clone(),
        analyses: ambiguity
            .analyses_for_token(crate::analysis::TokenIndex::new(token_index))
            .to_vec(),
    })
}

fn member_for_token<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    token_index: usize,
) -> CoordinationMember<'a> {
    CoordinationMember {
        token_index: crate::analysis::TokenIndex::new(token_index),
        token: tokens[token_index].clone(),
        analyses: ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(token_index)).to_vec(),
    }
}

fn coordination_blockers(
    members: &[CoordinationMember<'_>],
    island: &SyntacticIsland,
    islands: &SyntacticIslandMap,
) -> Vec<SuppressionReason> {
    let mut blockers = island.blockers.clone();
    for pair in members.windows(2) {
        if !islands.can_link_tokens(pair[0].token_index.get(), pair[1].token_index.get()) {
            blockers.push(SuppressionReason::UnsafeBoundary);
        }
    }
    blockers.sort_unstable();
    blockers.dedup();
    blockers
}
