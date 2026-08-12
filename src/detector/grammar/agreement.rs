fn adj_noun_agreement_demo_detector(rule: &Rule, ctx: &DetectorContext<'_>, message: &str) -> Result<Vec<Issue>> {
    agreement_graph_detector(
        rule,
        ctx,
        message,
        AgreementGraphEdgeKind::ModifierHead,
        demo_adjacent_modifier_head_edge,
    )
}

fn subject_predicate_agreement_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut issues = agreement_graph_detector(
        rule,
        ctx,
        message,
        AgreementGraphEdgeKind::SubjectPredicate,
        subject_predicate_edge_is_reportable,
    )?;
    issues.extend(agreement_graph_detector(
        rule,
        ctx,
        message,
        AgreementGraphEdgeKind::CoordinatedSubjectPredicate,
        |_ctx, _edge| true,
    )?);
    Ok(issues)
}

fn subject_predicate_edge_is_reportable(
    _ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    !semantic_gender_predicate_is_allowed(edge)
}

fn semantic_gender_predicate_is_allowed(edge: &crate::syntax::AgreementGraphEdge<'_>) -> bool {
    if edge.right.analyses.is_empty() {
        return false;
    }
    let predicate_genders = edge
        .right
        .analyses
        .iter()
        .filter(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Verb | crate::morph::PartOfSpeech::Participle
            ) && analysis.features.tense == Some(crate::morph::Tense::Past)
                && analysis.features.number == Some(crate::morph::Number::Singular)
        })
        .filter_map(|analysis| analysis.features.gender)
        .collect::<BTreeSet<_>>();
    let mut predicate_genders = predicate_genders.into_iter();
    let Some(predicate_gender) = predicate_genders.next() else {
        return false;
    };
    if predicate_genders.next().is_some() {
        return false;
    }

    edge.left.analyses.iter().any(|analysis| {
        crate::morph::subject_allows_semantic_gender_agreement(analysis, predicate_gender)
    })
}

fn nominal_group_modifier_agreement_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    agreement_graph_detector(
        rule,
        ctx,
        message,
        AgreementGraphEdgeKind::ModifierHead,
        nominal_group_modifier_edge,
    )
}

fn agreement_graph_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
    kind: AgreementGraphEdgeKind,
    should_report: impl Fn(&DetectorContext<'_>, &crate::syntax::AgreementGraphEdge<'_>) -> bool,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    let mut reported = BTreeSet::new();

    for edge in ctx.fact_store().agreement_graph().conflicts_by_kind(kind) {
        if !should_report(ctx, edge) {
            continue;
        }
        if !reported.insert((edge.span.start, edge.span.end, edge.kind)) {
            continue;
        }
        let mut issue = mk_issue(rule, ctx, edge.span, message.to_owned(), None);
        issue.proof = Some(agreement_edge_proof(edge));
        issue.replacement = match edge.kind {
            AgreementGraphEdgeKind::SubjectPredicate => subject_predicate_replacement(ctx, edge),
            AgreementGraphEdgeKind::CoordinatedSubjectPredicate => {
                coordinated_subject_predicate_replacement(ctx, edge)
            }
            AgreementGraphEdgeKind::ModifierHead => modifier_head_replacement(ctx, edge),
            _ => None,
        };
        out.push(issue);
    }

    Ok(out)
}

fn demo_adjacent_modifier_head_edge(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    let words = word_tokens_in_span(ctx.tokens(), edge.span);
    if words.len() != 2 {
        return false;
    }
    let [left, right] = words.as_slice() else {
        return false;
    };
    if left.span != edge.left.token.span || right.span != edge.right.token.span {
        return false;
    }
    !word_before_span_blocks_demo_agreement(ctx.tokens(), edge.span, ctx.morph)
}

fn nominal_group_modifier_edge(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    let words = word_tokens_in_span(ctx.tokens(), edge.span);
    let span_matches_semantic_terms = matches!(words.len(), 2 | 3)
        && words.first().is_some_and(|token| token.span == edge.left.token.span)
        && words.last().is_some_and(|token| token.span == edge.right.token.span);
    span_matches_semantic_terms
        && !word_before_span_is_numeral(ctx.tokens(), edge.span, ctx.morph)
}

fn word_before_span_is_numeral(
    tokens: &[Token<'_>],
    span: Span,
    morph: &dyn MorphAnalyzer,
) -> bool {
    tokens
        .iter()
        .take_while(|token| token.span.start < span.start)
        .filter(|token| token.kind == TokenKind::Word)
        .last()
        .is_some_and(|token| token_is_known_numeral_component(token, morph))
}

fn word_before_span_blocks_demo_agreement(
    tokens: &[Token<'_>],
    span: Span,
    morph: &dyn MorphAnalyzer,
) -> bool {
    tokens
        .iter()
        .take_while(|token| token.span.start < span.start)
        .filter(|token| token.kind == TokenKind::Word)
        .last()
        .is_some_and(|token| {
            token_is_unambiguous_numeral(token, morph)
                || token_has_unambiguous_pos(token, morph, PartOfSpeech::Preposition)
        })
}
