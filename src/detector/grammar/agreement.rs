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
        AgreementGraphEdgeKind::QuantifiedSubjectPredicate,
        quantified_subject_predicate_edge_is_reportable,
    )?);
    issues.extend(agreement_graph_detector(
        rule,
        ctx,
        message,
        AgreementGraphEdgeKind::CoordinatedSubjectPredicate,
        legacy_coordinated_subject_predicate_edge_is_reportable,
    )?);
    Ok(issues)
}

fn coordinated_subject_predicate_agreement_precise_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    agreement_graph_detector(
        rule,
        ctx,
        message,
        AgreementGraphEdgeKind::CoordinatedSubjectPredicate,
        modified_coordinated_subject_predicate_edge_is_reportable,
    )
}

fn subject_predicate_order_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let edges = crate::syntax::subject_predicate_order_expanded_edges(
        ctx.tokens(),
        &|index| {
            ctx.analysis
                .analyses_for_token_index(crate::analysis::TokenIndex::new(index))
                .to_vec()
        },
        ctx.fact_store().islands(),
    );
    let existing_pairs = ctx
        .fact_store()
        .agreement_graph()
        .edges()
        .iter()
        .filter(|edge| edge.kind == AgreementGraphEdgeKind::SubjectPredicate)
        .map(|edge| {
            (
                edge.left.token.span.start,
                edge.left.token.span.end,
                edge.right.token.span.start,
                edge.right.token.span.end,
            )
        })
        .collect::<BTreeSet<_>>();
    let mut reported = BTreeSet::new();
    let mut out = Vec::new();

    for edge in edges.into_iter().filter(|edge| edge.is_conflict()) {
        let pair_key = (
            edge.left.token.span.start,
            edge.left.token.span.end,
            edge.right.token.span.start,
            edge.right.token.span.end,
        );
        if existing_pairs.contains(&pair_key)
            || ctx.analysis.span_overlaps_grammar_opaque(edge.span)
            || !subject_predicate_edge_is_reportable(ctx, &edge)
            || !reported.insert(pair_key)
        {
            continue;
        }
        if let Some(review) = modal_predicate_review(rule, ctx, message, &edge) {
            out.push(review);
            continue;
        }
        let mut issue = mk_issue(rule, ctx, edge.span, message.to_owned(), None);
        issue.proof = Some(agreement_edge_proof(&edge));
        issue.replacement = subject_predicate_replacement(ctx, &edge);
        out.push(issue);
    }
    Ok(out)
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
        if should_report(ctx, edge)
            && let Some(issue) = agreement_conflict_issue(rule, ctx, message, edge)
            && reported.insert((edge.span.start, edge.span.end, edge.kind))
        {
            out.push(issue);
        }
    }

    Ok(out)
}

/// Graph conflicts and detector-built edges must pass through the same
/// attachment decision. A conflict with the literal noun is not proof that a
/// plural group reading is impossible, nor permission to repair its number.
fn agreement_conflict_issue(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> Option<Issue> {
    use crate::syntax::NominalAttachmentDecision;

    let shared_head = coordinated_shared_head_span(ctx, edge);
    let issue_span = agreement_diagnostic_span(ctx, edge, shared_head)?;
    if let Some(review) = modal_predicate_review(rule, ctx, message, edge) {
        return Some(review);
    }
    if edge.kind == AgreementGraphEdgeKind::ModifierHead
        && relative_pronoun_owns_clause_slot(ctx, edge.left.token_index.get(), &edge.left.analyses)
    {
        return None;
    }
    let report_only = if edge.kind.is_nominal_attachment() {
        let evidence = ctx.fact_store().nominal_attachment_evidence(edge);
        match evidence.decision {
            NominalAttachmentDecision::Accept | NominalAttachmentDecision::Abstain => return None,
            NominalAttachmentDecision::ReportOnly => Some(evidence),
            NominalAttachmentDecision::ReportAndRepair => None,
        }
    } else {
        None
    };

    let mut proof = agreement_edge_proof(edge);
    if let Some(span) = shared_head {
        proof = proof.with_fact(crate::syntax::DiagnosticFact::new(
            "contrastive_shared_head",
            &ctx.text[span.start..span.end],
            Some(span),
        ));
    }
    let replacement = if let Some(evidence) = report_only {
        proof = evidence.annotate_proof(proof, edge.span);
        None
    } else {
        match edge.kind {
            AgreementGraphEdgeKind::SubjectPredicate
            | AgreementGraphEdgeKind::QuantifiedSubjectPredicate => {
                subject_predicate_replacement(ctx, edge)
            }
            AgreementGraphEdgeKind::CoordinatedSubjectPredicate => {
                coordinated_subject_predicate_replacement(ctx, edge, issue_span)
            }
            AgreementGraphEdgeKind::ModifierHead
            | AgreementGraphEdgeKind::PostpositiveParticipleHead => {
                modifier_head_replacement(ctx, edge)
            }
            AgreementGraphEdgeKind::RelativePronounAntecedent => {
                relative_pronoun_antecedent_replacement(ctx, edge)
            }
            _ => None,
        }
    };
    let mut issue = mk_issue(rule, ctx, issue_span, message.to_owned(), replacement);
    issue.proof = Some(proof);
    Some(issue)
}

fn coordinated_shared_head_span(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> Option<Span> {
    if edge.kind != AgreementGraphEdgeKind::CoordinatedSubjectPredicate {
        return None;
    }
    let first = ctx
        .fact_store()
        .nominal_references()
        .for_head(edge.left.token_index)
        .iter()
        .find(|candidate| candidate.kind == crate::syntax::NominalReferenceKind::SharedHead)?
        .members
        .first()?;
    Some(Span::new(
        ctx.tokens()[first.get()].span.start,
        edge.left.token.span.end,
    ))
}

/// A proven shared-head subject edge may cross plain foreign words
/// inside its participial phrase. Keep the complete evidence span in
/// the proof, but report and edit only the Russian predicate. All other
/// opaque crossings remain forbidden.
fn agreement_diagnostic_span(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
    shared_head: Option<Span>,
) -> Option<Span> {
    if !ctx.analysis.span_overlaps_grammar_opaque(edge.span) {
        return Some(edge.span);
    }
    if edge.span.start != shared_head?.start
        || edge.left.token.span.end >= edge.right.token.span.start
        || !crate::technical::only_plain_foreign_overlaps(
            ctx.text, ctx.analysis.technical_spans(), edge.span,
            Span::new(edge.left.token.span.end, edge.right.token.span.start),
        )
    {
        return None;
    }
    Some(edge.right.token.span)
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
    if token_is_proven_predicate_in_agreement_graph(ctx, edge.right.token.span) {
        return false;
    }
    let before_modifier = &ctx.text[..edge.left.token.span.start];
    if before_modifier
        .trim_end_matches([' ', '\t'])
        .chars()
        .next_back()
        .is_some_and(|ch| matches!(ch, ',' | ';' | ':' | '—' | '–'))
    {
        return false;
    }
    let left_lexical_analyses = ctx.morph.analyze(edge.left.token.text);
    let left_has_full_participle = left_lexical_analyses.iter().any(|analysis| {
        (analysis.pos == PartOfSpeech::Participle
            || analysis.features.normalized_tags.contains("prtf"))
            && analysis.features.adjective_form != Some(crate::morph::AdjectiveForm::Short)
    });
    let left_has_ordinary_full_adjective = left_lexical_analyses.iter().any(|analysis| {
        analysis.pos == PartOfSpeech::Adjective
            && !analysis.features.normalized_tags.contains("prtf")
            && analysis.features.adjective_form != Some(crate::morph::AdjectiveForm::Short)
    });
    if left_has_full_participle && !left_has_ordinary_full_adjective {
        // Adjacent full participles are safe for the basic rule only when
        // case+number already establish the noun as their attributive head.
        // Otherwise the noun can be the participle's own complement
        // (`используемый тестами`, `пережившие консолидацию`).
        let right_lexical_analyses = ctx.morph.analyze(edge.right.token.text);
        let attachment_is_proven = left_lexical_analyses.iter().any(|modifier| {
            (modifier.pos == PartOfSpeech::Participle
                || modifier.features.normalized_tags.contains("prtf"))
                && right_lexical_analyses.iter().any(|head| {
                    head.pos == PartOfSpeech::Noun
                        && modifier.features.case.is_some()
                        && modifier.features.case == head.features.case
                        && modifier.features.number.is_some()
                        && modifier.features.number == head.features.number
                })
        });
        if !attachment_is_proven {
            return false;
        }
    }
    if matches!(
        lower_ru(edge.right.token.text).as_str(),
        "и" | "или" | "либо" | "да"
    ) || crate::morph::is_known_russian_preposition(edge.right.token.text)
    {
        return false;
    }
    if edge.right.token.text.chars().any(|ch| ch.is_ascii_alphabetic())
        && !latin_hybrid_has_russian_lexical_head(edge.right.token.text)
    {
        return false;
    }
    let words = word_tokens_in_span(ctx.tokens(), edge.span);
    if words.len() == 3 {
        let middle = ctx.morph.analyze(words[1].text);
        if middle.iter().any(|analysis| analysis.pos == PartOfSpeech::Noun) {
            return false;
        }
    }
    let span_matches_semantic_terms = matches!(words.len(), 2 | 3)
        && words.first().is_some_and(|token| token.span == edge.left.token.span)
        && words.last().is_some_and(|token| token.span == edge.right.token.span);
    let middle_word_is_modifier = words.len() != 3
        || ctx
            .morph
            .analyze(words[1].text)
            .iter()
            .any(|analysis| analysis.pos.can_modify_noun());
    span_matches_semantic_terms
        && middle_word_is_modifier
        && !word_before_span_is_numeral(ctx.tokens(), edge.span, ctx.morph)
}


fn token_is_proven_predicate_in_agreement_graph(
    ctx: &DetectorContext<'_>,
    span: Span,
) -> bool {
    ctx.fact_store().agreement_graph().edges().iter().any(|candidate| {
        matches!(
            candidate.kind,
            crate::syntax::AgreementGraphEdgeKind::SubjectPredicate
                | crate::syntax::AgreementGraphEdgeKind::QuantifiedSubjectPredicate
                | crate::syntax::AgreementGraphEdgeKind::CoordinatedSubjectPredicate
        ) && candidate.right.token.span == span
            && candidate.confidence.is_actionable()
            && candidate.blockers.is_empty()
            && candidate.right.role == crate::syntax::MorphosyntacticRole::Predicate
    })
}

fn latin_hybrid_has_russian_lexical_head(value: &str) -> bool {
    let Some((prefix, head)) = value.rsplit_once(['-', '‑', '–']) else {
        return false;
    };
    prefix.chars().any(|ch| ch.is_ascii_alphabetic())
        && !prefix.chars().any(|ch| matches!(ch, '\u{0400}'..='\u{052F}'))
        && head.chars().all(|ch| matches!(ch, '\u{0400}'..='\u{052F}'))
        && head.chars().count() >= 3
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
