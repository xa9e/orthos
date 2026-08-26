fn initial_subordinate_instruction_comma_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    markers: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let marker_set = markers.iter().map(|value| lower_ru(value)).collect::<HashSet<_>>();
    let words = ctx.word_tokens();
    let mut out = Vec::new();

    for sentence in sentence_spans(ctx.text) {
        let sentence_words = words
            .iter()
            .filter(|token| sentence.start <= token.span.start && token.span.end <= sentence.end)
            .skip_while(|token| {
                matches!(token.text, "-" | "*" | "+")
                    && is_markdown_fragment_line_at(ctx.text, token.span.start)
            })
            .collect::<Vec<_>>();
        let Some(marker) = sentence_words.first() else { continue; };
        let canonical_marker = ctx
            .fact_store()
            .clause_dependency_graph()
            .link_for_marker_start(marker.span.start)
            .map(|link| lower_ru(&link.marker.canonical))
            .unwrap_or_else(|| lower_ru(marker.text));
        if !marker_set.contains(&canonical_marker)
            || ctx.analysis.span_overlaps_grammar_opaque(marker.span)
        {
            continue;
        }

        let explicit_then = sentence_words
            .iter()
            .skip(2)
            .take(14)
            .find(|token| lower_ru(token.text) == "то");
        let (boundary_before, main_predicate, subordinate_predicate) =
            if let Some(then_token) = explicit_then {
                let Some(main_predicate) = sentence_words
                    .iter()
                    .filter(|token| token.span.start > then_token.span.end)
                    .take(10)
                    .find(|token| token_proves_predicate(ctx, token))
                else {
                    continue;
                };
                let Some(subordinate_predicate) = sentence_words
                    .iter()
                    .rev()
                    .find(|token| {
                        token.span.start < then_token.span.start
                            && token_is_proven_nonimperative_predicate(ctx, token)
                    })
                else {
                    continue;
                };
                (
                    (*then_token).clone(),
                    (*main_predicate).clone(),
                    (*subordinate_predicate).clone(),
                )
            } else if let Some(boundary) =
                proven_initial_subordinate_finite_boundary(ctx, &sentence_words)
            {
                boundary
            } else {
                let Some(main_predicate) = sentence_words
                    .iter()
                    .skip(2)
                    .take(14)
                    .find(|token| token_is_proven_instruction_predicate(ctx, token))
                else {
                    continue;
                };
                let subordinate_words = sentence_words
                    .iter()
                    .skip(1)
                    .take_while(|token| token.span.start < main_predicate.span.start)
                    .collect::<Vec<_>>();
                let Some(subordinate_predicate) = subordinate_words
                    .iter()
                    .rev()
                    .find(|token| token_is_proven_nonimperative_predicate(ctx, token))
                else {
                    continue;
                };
                let Some(previous) = sentence_words
                    .iter()
                    .take_while(|token| token.span.start < main_predicate.span.start)
                    .last()
                else {
                    continue;
                };
                if previous.span != subordinate_predicate.span {
                    continue;
                }
                (
                    (*main_predicate).clone(),
                    (*main_predicate).clone(),
                    (**subordinate_predicate).clone(),
                )
            };

        let Some(previous) = sentence_words
            .iter()
            .take_while(|token| token.span.start < boundary_before.span.start)
            .last()
        else {
            continue;
        };
        let gap = &ctx.text[previous.span.end..boundary_before.span.start];
        if gap.is_empty() || gap.contains(['\n', '\r']) || !gap.chars().all(char::is_whitespace) {
            continue;
        }
        let covered = Span::new(marker.span.start, main_predicate.span.end);
        if ctx.analysis.span_overlaps_grammar_opaque(covered) {
            continue;
        }
        let candidate = Span::new(previous.span.end, boundary_before.span.start);
        let mut issue = mk_issue(rule, ctx, candidate, message.to_owned(), Some(", ".to_owned()));
        issue.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::PunctuationConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_fact(crate::syntax::DiagnosticFact::new(
                "subordinate_marker", marker.text, Some(marker.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "subordinate_predicate", subordinate_predicate.text, Some(subordinate_predicate.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "main_predicate", main_predicate.text, Some(main_predicate.span),
            ))
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "missing_comma_after_initial_subordinate_clause".to_owned(),
                expected: vec!["comma before main clause".to_owned()],
                observed: vec!["whitespace only".to_owned()],
                span: candidate,
            }),
        );
        out.push(issue);
    }
    Ok(out)
}

fn token_is_proven_nonimperative_predicate(ctx: &DetectorContext<'_>, token: &Token<'_>) -> bool {
    let analyses = crate::morph::prefer_project_analyses(ctx.morph.analyze(token.text));
    !analyses.is_empty() && analyses.iter().all(|analysis| {
        analysis.supports_subject_predicate_agreement()
            && analysis.features.mood != Some(crate::morph::Mood::Imperative)
    })
}

fn proven_initial_subordinate_finite_boundary<'a>(
    ctx: &DetectorContext<'a>,
    words: &[&Token<'a>],
) -> Option<(Token<'a>, Token<'a>, Token<'a>)> {
    let marker = *words.first()?;
    let facts = ctx.fact_store();
    let link = facts
        .clause_dependency_graph()
        .link_for_marker_start(marker.span.start)?;
    if !link.is_actionable()
        || link.order != crate::syntax::ClauseDependencyOrder::DependentBeforeParent
    {
        return None;
    }
    let subordinate_predicate = link.dependent_predicate.as_ref()?;
    let main_predicate = link.parent_predicate.as_ref()?;
    let main_core = facts
        .clause_cores()
        .iter()
        .find(|core| core.predicate.token_index == main_predicate.token_index)?;
    let boundary_before = if main_core.subject.token.span.start < main_core.predicate.token.span.start {
        main_core.subject.token.clone()
    } else {
        main_core.predicate.token.clone()
    };
    Some((
        boundary_before,
        main_predicate.token.clone(),
        subordinate_predicate.token.clone(),
    ))
}
