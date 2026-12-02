fn missing_comma_before_subordinator_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    markers: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let marker_set: HashSet<String> = markers.iter().map(|s| lower_ru(s)).collect();
    let document = SyntaxDocument::with_clause_markers(ctx.text, &marker_set);
    let mut out = Vec::new();

    for boundary in document.clause_boundaries() {
        let temporal_candidate = boundary.kind == ClauseBoundaryKind::Ambiguous
            && matches!(boundary.marker.canonical.as_str(), "когда" | "пока");
        if !temporal_candidate && (boundary.kind != ClauseBoundaryKind::BeforeMarker
            || !boundary.confidence.is_actionable())
        {
            continue;
        }

        let token = &document.tokens()[boundary.marker.start_token()];
        // A separable nested conjunction has its own stronger, more specific
        // rule. Do not issue the same separator repair under the generic ID.
        if ctx.fact_store().clause_dependency_graph().junctions().iter().any(|junction| {
            junction.inner_marker.span == boundary.marker.span && junction.requires_opening_comma()
        }) {
            continue;
        }
        if subordinator_is_first_word_of_sentence(ctx, token.span) {
            continue;
        }
        if ctx.analysis.span_overlaps_technical(token.span)
            || subordinator_boundary_is_nonactionable(ctx, token)
            || is_markdown_heading_line_at(ctx.text, token.span.start)
            || (lower_ru(token.text) == "хотя"
                && next_word_after_span_is(ctx, token.span, "бы"))
        {
            continue;
        }
        if is_stable_predicative_multiword_subordinator(&boundary.marker.canonical) {
            if let Some(issue) = stable_multiword_subordinator_comma_issue(
                rule,
                ctx,
                &boundary.marker,
                message,
            ) {
                out.push(issue);
            }
            continue;
        }
        if let Some(issue) = multiword_subordinator_comma_issue(rule, ctx, token, message) {
            out.push(issue);
            continue;
        }
        if previous_word_before_span(ctx, token.span).is_some_and(|previous| {
            is_subordinator_focus_particle(previous.text)
        }) {
            continue;
        }
        let Some(link) = ctx
            .fact_store()
            .clause_dependency_graph()
            .link_for_marker_start(boundary.marker.span.start)
            .filter(|link| {
                if temporal_candidate {
                    link.proves_explicit_temporal_boundary(ctx.text, ctx.fact_store().clause_cores())
                } else {
                    link.proves_subordinate_boundary()
                }
            })
        else {
            continue;
        };
        let left_predicate = &link.parent_predicate.as_ref().expect("proven parent").token;
        let right_predicate = &link
            .boundary_evidence_predicate
            .as_ref()
            .expect("proven dependent-side predicate")
            .token;
        // Replace the actual separator, not the conjunction: otherwise
        // "знаю что" would become "знаю , что".
        let Some(previous) = previous_word_before_span(ctx, token.span) else {
            continue;
        };
        let gap = Span::new(previous.span.end, token.span.start);
        if gap.start == gap.end
            || !plain_same_line_gap(ctx.text, gap.start, gap.end)
            || ctx.analysis.span_overlaps_grammar_opaque(Span::new(previous.span.start, token.span.end))
        {
            continue;
        }
        let mut issue = mk_issue(
            rule,
            ctx,
            gap,
            message.to_owned(),
            Some(", ".to_owned()),
        );
        issue.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::PunctuationConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_fact(crate::syntax::DiagnosticFact::new(
                "subordinator",
                boundary.marker.canonical.clone(),
                Some(boundary.marker.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "left_clause_predicate",
                left_predicate.text,
                Some(left_predicate.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "right_clause_predicate",
                right_predicate.text,
                Some(right_predicate.span),
            ))
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "missing_comma_before_proven_subordinate_clause".to_owned(),
                expected: vec!["comma before subordinate clause".to_owned()],
                observed: vec!["no separator".to_owned()],
                span: gap,
            }),
        );
        out.push(issue);
    }
    Ok(out)
}


fn subordinator_is_first_word_of_sentence(ctx: &DetectorContext<'_>, marker: Span) -> bool {
    let prefix = &ctx.text[..marker.start];
    let before_marker = prefix.trim_end_matches([' ', '\t']);
    if before_marker.is_empty()
        || before_marker.ends_with("\n\n")
        || before_marker.ends_with("\r\n\r\n")
    {
        return true;
    }
    let Some(sentence) = sentence_spans(ctx.text)
        .into_iter()
        .find(|sentence| sentence.start <= marker.start && marker.end <= sentence.end)
    else {
        return false;
    };
    !ctx.word_tokens().iter().any(|token| {
        sentence.start <= token.span.start && token.span.end <= marker.start
    })
}

fn introductory_phrase_comma_detector(rule: &Rule, ctx: &DetectorContext<'_>, phrases: &[String], message: &str) -> Result<Vec<Issue>> {
    let phrase_set: HashSet<String> = phrases.iter().map(|s| lower_ru(s)).collect();
    let single_word_phrases = phrase_set
        .iter()
        .filter(|phrase| phrase.chars().all(|ch| ch.is_alphabetic() || ch == 'ё' || ch == 'Ё'))
        .cloned()
        .collect::<HashSet<_>>();
    let mut out = introductory_phrase_slots(rule, ctx, &single_word_phrases, message);
    out.extend(introductory_construction_issues(
        rule,
        ctx,
        &phrase_set,
        message,
    ));
    out.sort_by_key(|issue| (issue.span.start, issue.span.end, issue.rule_id.clone()));
    out.dedup_by_key(|issue| (issue.span.start, issue.span.end, issue.rule_id.clone()));
    Ok(out)
}

fn introductory_phrase_slots(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    single_word_phrases: &HashSet<String>,
    message: &str,
) -> Vec<Issue> {
    let starts = sentence_starts(ctx.text).into_iter().collect::<HashSet<_>>();
    ctx.fact_store()
        .punctuation_slots()
        .iter()
        .filter(|slot| single_word_phrases.contains(&lower_ru(slot.left_token.text)))
        .filter(|slot| slot.after_introductory_candidate)
        .filter(|slot| starts.contains(&slot.left_token.span.start))
        .filter(|slot| !introductory_candidate_is_nominal_predicate(ctx, slot))
        .filter(|slot| slot.missing_expected_mark(PunctuationMark::Comma))
        .map(|slot| {
            let mut issue = mk_issue(
                rule,
                ctx,
                slot.span,
                message.to_owned(),
                Some(", ".to_owned()),
            );
            issue.proof = Some(punctuation_slot_proof(slot, PunctuationMark::Comma));
            issue
        })
        .collect()
}

fn introductory_construction_issues(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    phrase_set: &HashSet<String>,
    message: &str,
) -> Vec<Issue> {
    ctx.fact_store()
        .introductory_constructions()
        .iter()
        .filter(|construction| phrase_set.contains(&construction.canonical))
        .filter(|construction| construction.requires_closing_comma())
        .filter(|construction| {
            !ctx.analysis.span_overlaps_grammar_opaque(construction.separator_gap)
                && !is_inside_punctuation_safe_zone(ctx.text, construction.separator_gap.start)
        })
        .map(|construction| {
            let mut issue = mk_issue(
                rule,
                ctx,
                construction.separator_gap,
                message.to_owned(),
                Some(", ".to_owned()),
            );
            issue.proof = Some(
                crate::syntax::DiagnosticProof::new(
                    crate::syntax::DiagnosticProofKind::PunctuationConflict,
                    construction.confidence,
                )
                .with_fact(crate::syntax::DiagnosticFact::new(
                    "introductory_construction",
                    construction.canonical.clone(),
                    Some(construction.span),
                ))
                .with_conflict(crate::syntax::DiagnosticConflict {
                    kind: "missing_comma_after_introductory_construction".to_owned(),
                    expected: vec!["comma after introductory construction".to_owned()],
                    observed: vec!["whitespace only".to_owned()],
                    span: construction.separator_gap,
                }),
            );
            issue
        })
        .collect()
}

fn unbalanced_quotes_detector(rule: &Rule, ctx: &DetectorContext<'_>, message: &str) -> Result<Vec<Issue>> {
    let mut stack: Vec<(char, usize)> = Vec::new();
    let mut out = Vec::new();
    for (idx, ch) in ctx.text.char_indices() {
        match ch {
            '«' => stack.push(('«', idx)),
            '»' => {
                if let Some(('«', _)) = stack.last() {
                    stack.pop();
                } else {
                    out.push(mk_issue(rule, ctx, Span::new(idx, idx + ch.len_utf8()), message.to_owned(), None));
                }
            }
            _ => {}
        }
    }
    for (_, idx) in stack {
        out.push(mk_issue(rule, ctx, Span::new(idx, idx + '«'.len_utf8()), message.to_owned(), None));
    }
    Ok(out)
}

fn unpaired_delimiters_detector(rule: &Rule, ctx: &DetectorContext<'_>, pairs: &[String], message: &str) -> Result<Vec<Issue>> {
    let delimiter_pairs = parse_delimiter_pairs(pairs);
    let open_to_close: HashMap<char, char> = delimiter_pairs.iter().copied().collect();
    let close_to_open: HashMap<char, char> = delimiter_pairs.iter().map(|(o, c)| (*c, *o)).collect();
    let mut stack: Vec<(char, usize)> = Vec::new();
    let mut out = Vec::new();

    for (idx, ch) in ctx.text.char_indices() {
        if open_to_close.contains_key(&ch) {
            stack.push((ch, idx));
            continue;
        }
        if let Some(expected_open) = close_to_open.get(&ch) {
            match stack.pop() {
                Some((open, _)) if &open == expected_open => {}
                _ => out.push(mk_issue(rule, ctx, Span::new(idx, idx + ch.len_utf8()), message.to_owned(), None)),
            }
        }
    }

    for (open, idx) in stack {
        out.push(mk_issue(rule, ctx, Span::new(idx, idx + open.len_utf8()), message.to_owned(), None));
    }
    Ok(out)
}
