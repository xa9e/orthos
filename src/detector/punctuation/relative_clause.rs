fn missing_comma_before_relative_clause_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for clause in ctx.fact_store().relative_clauses() {
        if !clause.is_actionable()
            || clause.antecedent.token.span.start >= clause.relative_pronoun.token.span.start
            || relative_pronoun_is_nominal_modifier(ctx, clause.relative_pronoun.token_index.get())
        {
            continue;
        }
        let span = Span::new(
            clause.antecedent.token.span.end,
            clause.relative_pronoun.token.span.start,
        );
        if span.start == span.end
            || ctx.analysis.span_overlaps_technical(clause.span)
            || ctx.analysis.span_overlaps_grammar_opaque(clause.span)
            || !seen.insert((span.start, span.end))
        {
            continue;
        }
        let gap = &ctx.text[span.start..span.end];
        if gap.contains(',')
            || gap.contains(['\n', '\r'])
            || gap.chars().any(|ch| matches!(ch, ';' | ':' | '—' | '–' | '.' | '!' | '?'))
        {
            continue;
        }
        let mut issue = mk_issue(
            rule,
            ctx,
            span,
            message.to_owned(),
            Some(format!(",{gap}")),
        );
        issue.proof = Some(relative_clause_opening_comma_proof(clause, span));
        out.push(issue);
    }
    Ok(out)
}

fn relative_clause_opening_comma_proof(
    clause: &crate::syntax::RelativeClauseCandidate<'_>,
    span: Span,
) -> crate::syntax::DiagnosticProof {
    crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::PunctuationConflict,
        clause.confidence,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_antecedent",
        clause.antecedent.token.text,
        Some(clause.antecedent.token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_pronoun",
        clause.relative_pronoun.token.text,
        Some(clause.relative_pronoun.token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_predicate",
        clause.predicate.token.text,
        Some(clause.predicate.token.span),
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "relative_clause_opening_comma".to_owned(),
        expected: vec![",".to_owned()],
        observed: vec!["missing".to_owned()],
        span,
    })
}

fn missing_comma_after_relative_clause_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for clause in ctx.fact_store().relative_clauses() {
        let Some(original_gap) = clause.closing_gap else {
            continue;
        };
        let Some(main_predicate) = clause.main_predicate.as_ref() else {
            continue;
        };
        let gap = relative_closing_gap_before_main_particle(ctx, clause, main_predicate)
            .unwrap_or(original_gap);
        if !clause.is_actionable()
            || clause.explicit_closing_comma
            || gap.start == gap.end
            || relative_pronoun_is_nominal_modifier(ctx, clause.relative_pronoun.token_index.get())
            || ctx.analysis.span_overlaps_technical(clause.span)
            || ctx.analysis.span_overlaps_grammar_opaque(clause.span)
        {
            continue;
        }
        let original_gap = &ctx.text[gap.start..gap.end];
        if original_gap.contains(['\n', '\r']) || !original_gap.chars().all(char::is_whitespace) {
            continue;
        }
        let mut issue = mk_issue(
            rule,
            ctx,
            gap,
            message.to_owned(),
            Some(format!(",{original_gap}")),
        );
        issue.proof = Some(relative_clause_closing_comma_proof(clause, main_predicate, gap));
        out.push(issue);
    }
    Ok(out)
}

fn relative_closing_gap_before_main_particle(
    ctx: &DetectorContext<'_>,
    clause: &crate::syntax::RelativeClauseCandidate<'_>,
    main_predicate: &crate::syntax::MorphosyntacticTerm<'_>,
) -> Option<Span> {
    let tokens = ctx.tokens();
    let main_index = main_predicate.token_index.get();
    let particle_index = previous_non_whitespace_token_index(tokens, main_index)?;
    if particle_index <= clause.predicate.token_index.get()
        || tokens[particle_index].kind != TokenKind::Word
        || !matches!(lower_ru(tokens[particle_index].text).as_str(), "не" | "ни")
    {
        return None;
    }
    let before_particle = previous_non_whitespace_token_index(tokens, particle_index)?;
    let gap = Span::new(tokens[before_particle].span.end, tokens[particle_index].span.start);
    (gap.start < gap.end && ctx.text[gap.start..gap.end].chars().all(char::is_whitespace)).then_some(gap)
}

fn relative_clause_closing_comma_proof(
    clause: &crate::syntax::RelativeClauseCandidate<'_>,
    main_predicate: &crate::syntax::MorphosyntacticTerm<'_>,
    span: Span,
) -> crate::syntax::DiagnosticProof {
    crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::PunctuationConflict,
        clause.confidence,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_pronoun",
        clause.relative_pronoun.token.text,
        Some(clause.relative_pronoun.token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_predicate",
        clause.predicate.token.text,
        Some(clause.predicate.token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "main_predicate",
        main_predicate.token.text,
        Some(main_predicate.token.span),
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "relative_clause_closing_comma".to_owned(),
        expected: vec![",".to_owned()],
        observed: vec!["missing".to_owned()],
        span,
    })
}

#[derive(Debug, Clone, Copy)]
struct ExpandedRelativeEvidence {
    antecedent_index: usize,
    phrase_end_index: usize,
    relative_index: usize,
    predicate_index: usize,
    opening_present: bool,
}

fn missing_comma_before_relative_clause_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for evidence in expanded_relative_evidence(ctx) {
        if evidence.opening_present || basic_relative_opening_is_actionable(ctx, evidence.relative_index) {
            continue;
        }
        let insertion = ctx.tokens()[evidence.phrase_end_index].span.end;
        if !seen.insert(insertion) {
            continue;
        }
        let span = Span::new(insertion, insertion);
        let mut issue = mk_issue(rule, ctx, span, message.to_owned(), Some(",".to_owned()));
        issue.proof = Some(expanded_relative_opening_proof(ctx, evidence, span));
        out.push(issue);
    }
    Ok(out)
}

fn missing_comma_after_relative_clause_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for evidence in expanded_relative_evidence(ctx) {
        if basic_relative_closing_is_actionable(ctx, evidence.relative_index)
            || nested_relative_body_is_unresolved(ctx, evidence)
        {
            continue;
        }
        let Some(main_predicate_index) = expanded_main_predicate_after(ctx, evidence) else {
            continue;
        };
        if !expanded_main_continuation_is_reliable(ctx, evidence, main_predicate_index) {
            continue;
        }
        let main_start_index = main_clause_start_index(ctx, evidence, main_predicate_index);
        let Some(previous) = previous_non_whitespace_token_index(ctx.tokens(), main_start_index) else {
            continue;
        };
        if previous <= evidence.relative_index {
            continue;
        }
        let gap = Span::new(ctx.tokens()[previous].span.end, ctx.tokens()[main_start_index].span.start);
        if gap.start >= gap.end
            || !ctx.text[gap.start..gap.end].chars().all(char::is_whitespace)
            || ctx.analysis.span_overlaps_grammar_opaque(Span::new(
                ctx.tokens()[evidence.relative_index].span.start,
                ctx.tokens()[main_predicate_index].span.end,
            ))
            || !seen.insert(gap.start)
        {
            continue;
        }
        let span = Span::new(gap.start, gap.start);
        let mut issue = mk_issue(rule, ctx, span, message.to_owned(), Some(",".to_owned()));
        issue.proof = Some(expanded_relative_closing_proof(
            ctx,
            evidence,
            main_predicate_index,
            span,
        ));
        out.push(issue);
    }
    Ok(out)
}

fn expanded_relative_evidence(ctx: &DetectorContext<'_>) -> Vec<ExpandedRelativeEvidence> {
    let tokens = ctx.tokens();
    let mut out = Vec::new();
    for relative_index in 0..tokens.len() {
        if tokens[relative_index].kind != TokenKind::Word
            || !token_has_proven_relative_pronoun_parse(ctx, relative_index)
            || relative_pronoun_is_nominal_modifier(ctx, relative_index)
            || ctx.analysis.span_overlaps_technical(tokens[relative_index].span)
            || ctx.analysis.span_overlaps_grammar_opaque(tokens[relative_index].span)
            || is_inside_punctuation_safe_zone(ctx.text, tokens[relative_index].span.start)
        {
            continue;
        }
        let marker_start_index = relative_marker_start_index(ctx, relative_index);
        let Some(before_marker) = previous_non_whitespace_token_index(tokens, marker_start_index) else {
            continue;
        };
        let (opening_present, phrase_end_index) = if tokens[before_marker].kind == TokenKind::Punctuation
            && tokens[before_marker].text == ","
        {
            let Some(phrase_end) = previous_non_whitespace_token_index(tokens, before_marker) else {
                continue;
            };
            (true, phrase_end)
        } else if tokens[before_marker].kind == TokenKind::Word {
            if recent_comma_before_relative_marker(tokens, marker_start_index, 3) {
                continue;
            }
            (false, before_marker)
        } else {
            continue;
        };
        if tokens[phrase_end_index].kind != TokenKind::Word {
            continue;
        }
        let Some(antecedent_index) = expanded_relative_antecedent_index(ctx, phrase_end_index) else {
            continue;
        };
        let Some(predicate_index) = expanded_relative_predicate_index(ctx, relative_index) else {
            continue;
        };
        let evidence_span = Span::new(
            tokens[antecedent_index].span.start,
            tokens[predicate_index].span.end,
        );
        if ctx.analysis.span_overlaps_grammar_opaque(evidence_span) {
            continue;
        }
        out.push(ExpandedRelativeEvidence {
            antecedent_index,
            phrase_end_index,
            relative_index,
            predicate_index,
            opening_present,
        });
    }
    out
}

fn token_has_proven_relative_pronoun_parse(ctx: &DetectorContext<'_>, token_index: usize) -> bool {
    let analyses = crate::morph::prefer_project_analyses(
        ctx.fact_store()
            .ambiguity()
            .analyses_for_token(crate::analysis::TokenIndex::new(token_index))
            .to_vec(),
    );
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            analysis.lemma == "который" && analysis.pos.can_modify_noun()
        })
}

fn relative_pronoun_is_nominal_modifier(ctx: &DetectorContext<'_>, token_index: usize) -> bool {
    ctx.fact_store().nominal_groups().iter().any(|group| {
        group.is_actionable()
            && group.start_token() == token_index
            && group
                .modifiers
                .iter()
                .any(|modifier| modifier.token_index.get() == token_index)
            && group.head.token_index.get() > token_index
            && crate::syntax::nominal_group_roles_are_plausible(group, &|candidate_index| {
                crate::morph::prefer_project_analyses(
                    ctx.fact_store()
                        .ambiguity()
                        .analyses_for_token(crate::analysis::TokenIndex::new(candidate_index))
                        .to_vec(),
                )
            })
    })
}

fn relative_marker_start_index(ctx: &DetectorContext<'_>, relative_index: usize) -> usize {
    let tokens = ctx.tokens();
    let Some(previous) = previous_non_whitespace_token_index(tokens, relative_index) else {
        return relative_index;
    };
    if tokens[previous].kind != TokenKind::Word
        || !ctx.text[tokens[previous].span.end..tokens[relative_index].span.start]
            .chars()
            .all(char::is_whitespace)
    {
        return relative_index;
    }
    let analyses = crate::morph::prefer_project_analyses(
        ctx.fact_store()
            .ambiguity()
            .analyses_for_token(crate::analysis::TokenIndex::new(previous))
            .to_vec(),
    );
    if crate::morph::is_known_russian_preposition(tokens[previous].text)
        || (!analyses.is_empty()
            && analyses
                .iter()
                .all(|analysis| analysis.pos == crate::morph::PartOfSpeech::Preposition))
    {
        previous
    } else {
        relative_index
    }
}

fn expanded_relative_antecedent_index(ctx: &DetectorContext<'_>, phrase_end_index: usize) -> Option<usize> {
    let tokens = ctx.tokens();
    let mut current = Some(phrase_end_index);
    let mut words = 0usize;
    while let Some(index) = current {
        let token = &tokens[index];
        if token.kind == TokenKind::Punctuation {
            break;
        }
        if token.kind == TokenKind::Word {
            words += 1;
            if words > 6 {
                break;
            }
            if token_has_reliable_noun_parse(ctx, index) {
                return Some(index);
            }
            if !token_is_safe_antecedent_tail(ctx, index) {
                break;
            }
        } else if token.kind != TokenKind::Whitespace {
            break;
        }
        if index == 0 {
            break;
        }
        current = previous_non_whitespace_token_index(tokens, index);
    }
    None
}

fn token_has_reliable_noun_parse(ctx: &DetectorContext<'_>, token_index: usize) -> bool {
    let analyses = crate::morph::prefer_project_analyses(
        ctx.fact_store()
            .ambiguity()
            .analyses_for_token(crate::analysis::TokenIndex::new(token_index))
            .to_vec(),
    );
    !analyses.is_empty()
        && analyses
            .iter()
            .all(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
}

fn token_is_safe_antecedent_tail(ctx: &DetectorContext<'_>, token_index: usize) -> bool {
    let token = &ctx.tokens()[token_index];
    let analyses = crate::morph::prefer_project_analyses(
        ctx.fact_store()
            .ambiguity()
            .analyses_for_token(crate::analysis::TokenIndex::new(token_index))
            .to_vec(),
    );
    if analyses.is_empty() {
        return ctx.analysis.span_overlaps_technical(token.span)
            && !ctx.analysis.span_overlaps_grammar_opaque(token.span);
    }
    analyses.iter().all(|analysis| {
        matches!(
            analysis.pos,
            crate::morph::PartOfSpeech::Adjective
                | crate::morph::PartOfSpeech::Participle
                | crate::morph::PartOfSpeech::Numeral
                | crate::morph::PartOfSpeech::Preposition
        )
    })
}

fn expanded_relative_predicate_index(ctx: &DetectorContext<'_>, relative_index: usize) -> Option<usize> {
    let tokens = ctx.tokens();
    let mut words = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(relative_index + 1) {
        if token.kind == TokenKind::Punctuation {
            if token.text == ","
                || token
                    .text
                    .chars()
                    .any(|ch| matches!(ch, ';' | ':' | '.' | '!' | '?' | '—' | '–'))
            {
                break;
            }
            continue;
        }
        if token.kind != TokenKind::Word {
            continue;
        }
        words += 1;
        if words > 10 {
            break;
        }
        if proven_or_conservative_predicate(ctx, index) {
            return Some(index);
        }
    }
    None
}

fn proven_or_conservative_predicate(ctx: &DetectorContext<'_>, token_index: usize) -> bool {
    if ctx
        .fact_store()
        .predicate_cores()
        .iter()
        .any(|core| core.is_actionable() && core.predicate.token_index.get() == token_index)
    {
        return true;
    }
    let analyses = crate::morph::prefer_project_analyses(
        ctx.fact_store()
            .ambiguity()
            .analyses_for_token(crate::analysis::TokenIndex::new(token_index))
            .to_vec(),
    );
    if !analyses.is_empty() {
        return false;
    }
    let token = &ctx.tokens()[token_index];
    if ctx.analysis.span_overlaps_grammar_opaque(token.span)
        || ctx.analysis.span_overlaps_technical(token.span)
    {
        return false;
    }
    conservative_unknown_finite_surface(token.text)
        || conservative_unknown_short_predicate_with_subject(ctx, token_index)
}

fn conservative_unknown_finite_surface(surface: &str) -> bool {
    let lower = lower_ru(surface);
    if lower.chars().count() < 5
        || !lower
            .chars()
            .all(|ch| ch.is_alphabetic() && !ch.is_ascii_alphabetic())
    {
        return false;
    }
    [
        "ается", "яется", "уется", "ируется", "ывается", "ивается", "ется", "ётся", "ится",
        "атся", "ятся", "ются", "ает", "яет", "ует", "ирует", "ывает", "ивает", "аёт", "ёт",
        "ит",
    ]
    .iter()
    .any(|ending| lower.ends_with(ending))
}

fn conservative_unknown_short_predicate_with_subject(ctx: &DetectorContext<'_>, token_index: usize) -> bool {
    let lower = lower_ru(ctx.tokens()[token_index].text);
    if lower.chars().count() < 5
        || !["ен", "ена", "ено", "ены", "ан", "ана", "ано", "аны", "ян", "яна", "яно", "яны"]
            .iter()
            .any(|ending| lower.ends_with(ending))
    {
        return false;
    }
    next_word_token_index(ctx.tokens(), token_index)
        .is_some_and(|index| token_has_nominative_noun_parse(ctx, index))
}

fn token_has_nominative_noun_parse(ctx: &DetectorContext<'_>, token_index: usize) -> bool {
    let analyses = crate::morph::prefer_project_analyses(
        ctx.fact_store()
            .ambiguity()
            .analyses_for_token(crate::analysis::TokenIndex::new(token_index))
            .to_vec(),
    );
    !analyses.is_empty()
        && analyses.iter().all(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
        && analyses
            .iter()
            .any(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative))
}

fn basic_relative_opening_is_actionable(ctx: &DetectorContext<'_>, relative_index: usize) -> bool {
    ctx.fact_store().relative_clauses().iter().any(|clause| {
        clause.is_actionable()
            && clause.relative_pronoun.token_index.get() == relative_index
            && clause.antecedent.token.span.start < clause.relative_pronoun.token.span.start
            && !relative_pronoun_is_nominal_modifier(ctx, relative_index)
    })
}

fn basic_relative_closing_is_actionable(ctx: &DetectorContext<'_>, relative_index: usize) -> bool {
    ctx.fact_store().relative_clauses().iter().any(|clause| {
        clause.is_actionable()
            && clause.relative_pronoun.token_index.get() == relative_index
            && clause.main_predicate.is_some()
            && clause.closing_gap.is_some()
            && !clause.explicit_closing_comma
            && !relative_pronoun_is_nominal_modifier(ctx, relative_index)
    })
}

fn expanded_main_predicate_after(
    ctx: &DetectorContext<'_>,
    evidence: ExpandedRelativeEvidence,
) -> Option<usize> {
    let tokens = ctx.tokens();
    let mut words = 0usize;
    let mut skip_through = None;
    for index in evidence.predicate_index + 1..tokens.len() {
        if skip_through.is_some_and(|end| index <= end) {
            continue;
        }
        let token = &tokens[index];
        if token.kind == TokenKind::Punctuation {
            if token.text == "," {
                if let Some(nested_end) = reliable_punctuated_nested_clause_end(
                    ctx,
                    evidence.predicate_index,
                    index,
                ) {
                    words += tokens[index + 1..=nested_end]
                        .iter()
                        .filter(|token| token.kind == TokenKind::Word)
                        .count();
                    if words > 14 {
                        return None;
                    }
                    skip_through = Some(nested_end);
                    continue;
                }
                return None;
            }
            if token
                .text
                .chars()
                .any(|ch| matches!(ch, ';' | ':' | '.' | '!' | '?' | '—' | '–'))
            {
                return None;
            }
            continue;
        }
        if token.kind != TokenKind::Word {
            continue;
        }
        words += 1;
        if words > 14 {
            return None;
        }
        if token_starts_nested_subordinator(ctx, index) {
            if let Some(nested_end) = reliable_nested_clause_end_from_marker(
                ctx,
                evidence.predicate_index,
                index,
            ) {
                words += tokens[index + 1..=nested_end]
                    .iter()
                    .filter(|token| token.kind == TokenKind::Word)
                    .count();
                if words > 14 {
                    return None;
                }
                skip_through = Some(nested_end);
                continue;
            }
            return None;
        }
        if proven_or_conservative_predicate(ctx, index) {
            return Some(index);
        }
    }
    None
}

fn reliable_punctuated_nested_clause_end(
    ctx: &DetectorContext<'_>,
    parent_predicate_index: usize,
    comma_index: usize,
) -> Option<usize> {
    let tokens = ctx.tokens();
    let marker_index = next_word_token_index(tokens, comma_index)?;
    if tokens[comma_index + 1..marker_index]
        .iter()
        .any(|token| token.kind != TokenKind::Whitespace)
    {
        return None;
    }
    reliable_nested_clause_end_from_marker(ctx, parent_predicate_index, marker_index)
}

fn reliable_nested_clause_end_from_marker(
    ctx: &DetectorContext<'_>,
    parent_predicate_index: usize,
    marker_index: usize,
) -> Option<usize> {
    let tokens = ctx.tokens();
    let graph = ctx.fact_store().clause_dependency_graph();
    let link = graph.link_for_marker_start(tokens[marker_index].span.start)?;
    if !link.is_actionable()
        || !matches!(
            link.marker.kind,
            crate::syntax::ClauseMarkerKind::Subordinator
                | crate::syntax::ClauseMarkerKind::MultiwordSubordinator
        )
        || link.parent_predicate.as_ref()?.token_index.get() != parent_predicate_index
    {
        return None;
    }
    let nested_end = link.dependent_predicate.as_ref()?.token_index.get();
    if nested_end <= marker_index
        || tokens[marker_index..=nested_end].iter().any(|token| {
            token.kind == TokenKind::Punctuation
                && token
                    .text
                    .chars()
                    .any(|ch| matches!(ch, ',' | ';' | ':' | '.' | '!' | '?' | '—' | '–'))
        })
        || ctx.analysis.span_overlaps_grammar_opaque(Span::new(
            tokens[marker_index].span.start,
            tokens[nested_end].span.end,
        ))
    {
        return None;
    }
    Some(nested_end)
}

fn nested_relative_body_is_unresolved(ctx: &DetectorContext<'_>, evidence: ExpandedRelativeEvidence) -> bool {
    ctx.fact_store()
        .clause_boundaries()
        .boundaries()
        .iter()
        .any(|boundary| {
            let start = boundary.marker.start_token();
            evidence.relative_index < start
                && start <= evidence.predicate_index
                && boundary.confidence.is_actionable()
        })
}

fn token_starts_nested_subordinator(ctx: &DetectorContext<'_>, token_index: usize) -> bool {
    let word = lower_ru(ctx.tokens()[token_index].text);
    if matches!(
        word.as_str(),
        "что" | "чтобы" | "если" | "когда" | "пока" | "поскольку" | "хотя"
    ) {
        return true;
    }
    if matches!(word.as_str(), "потому" | "так" | "для" | "после") {
        let mut following = Vec::new();
        let mut current = token_index;
        for _ in 0..3 {
            let Some(next) = next_word_token_index(ctx.tokens(), current) else {
                break;
            };
            following.push(lower_ru(ctx.tokens()[next].text));
            current = next;
        }
        return (word == "потому" && following.first().is_some_and(|x| x == "что"))
            || (word == "так" && following.first().is_some_and(|x| matches!(x.as_str(), "что" | "как")))
            || (word == "для"
                && following.first().is_some_and(|x| x == "того")
                && following.get(1).is_some_and(|x| x == "чтобы"))
            || (word == "после"
                && following.first().is_some_and(|x| x == "того")
                && following.get(1).is_some_and(|x| x == "как"));
    }
    false
}

fn expanded_main_continuation_is_reliable(
    ctx: &DetectorContext<'_>,
    evidence: ExpandedRelativeEvidence,
    main_predicate_index: usize,
) -> bool {
    let antecedent_analyses = crate::morph::prefer_project_analyses(
        ctx.fact_store()
            .ambiguity()
            .analyses_for_token(crate::analysis::TokenIndex::new(evidence.antecedent_index))
            .to_vec(),
    );
    let antecedent_can_be_main_subject = antecedent_analyses.iter().any(|analysis| {
        analysis.pos == crate::morph::PartOfSpeech::Noun
            && analysis.features.case == Some(crate::morph::Case::Nominative)
    });
    if antecedent_can_be_main_subject {
        return true;
    }
    ctx.fact_store().clause_cores().iter().any(|core| {
        core.is_actionable()
            && core.predicate.token_index.get() == main_predicate_index
            && core.subject.token_index.get() > evidence.predicate_index
    })
}

fn main_clause_start_index(
    ctx: &DetectorContext<'_>,
    evidence: ExpandedRelativeEvidence,
    main_predicate_index: usize,
) -> usize {
    if let Some(core) = ctx.fact_store().clause_cores().iter().find(|core| {
        core.is_actionable()
            && core.predicate.token_index.get() == main_predicate_index
            && core.subject.token_index.get() > evidence.predicate_index
            && core.subject.token_index.get() < main_predicate_index
    }) {
        return core.subject.token_index.get();
    }
    let Some(previous) = previous_non_whitespace_token_index(ctx.tokens(), main_predicate_index) else {
        return main_predicate_index;
    };
    if previous > evidence.predicate_index
        && ctx.tokens()[previous].kind == TokenKind::Word
        && matches!(lower_ru(ctx.tokens()[previous].text).as_str(), "не" | "ни")
    {
        previous
    } else {
        main_predicate_index
    }
}

fn recent_comma_before_relative_marker(tokens: &[Token<'_>], marker_start: usize, max_words: usize) -> bool {
    let mut current = previous_non_whitespace_token_index(tokens, marker_start);
    let mut words = 0usize;
    while let Some(index) = current {
        let token = &tokens[index];
        if token.kind == TokenKind::Punctuation {
            return token.text == ",";
        }
        if token.kind == TokenKind::Word {
            words += 1;
            if words > max_words {
                return false;
            }
        }
        if index == 0 {
            return false;
        }
        current = previous_non_whitespace_token_index(tokens, index);
    }
    false
}

fn previous_non_whitespace_token_index(tokens: &[Token<'_>], from: usize) -> Option<usize> {
    (0..from)
        .rev()
        .find(|index| tokens[*index].kind != TokenKind::Whitespace)
}

fn next_word_token_index(tokens: &[Token<'_>], from: usize) -> Option<usize> {
    tokens
        .iter()
        .enumerate()
        .skip(from + 1)
        .find_map(|(index, token)| (token.kind == TokenKind::Word).then_some(index))
}

fn expanded_relative_opening_proof(
    ctx: &DetectorContext<'_>,
    evidence: ExpandedRelativeEvidence,
    span: Span,
) -> crate::syntax::DiagnosticProof {
    crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::PunctuationConflict,
        crate::syntax::SyntaxConfidence::Strong,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_antecedent",
        ctx.tokens()[evidence.antecedent_index].text,
        Some(ctx.tokens()[evidence.antecedent_index].span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_pronoun",
        ctx.tokens()[evidence.relative_index].text,
        Some(ctx.tokens()[evidence.relative_index].span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_predicate",
        ctx.tokens()[evidence.predicate_index].text,
        Some(ctx.tokens()[evidence.predicate_index].span),
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "relative_clause_opening_comma_expanded".to_owned(),
        expected: vec![",".to_owned()],
        observed: vec!["missing".to_owned()],
        span,
    })
}

fn expanded_relative_closing_proof(
    ctx: &DetectorContext<'_>,
    evidence: ExpandedRelativeEvidence,
    main_predicate_index: usize,
    span: Span,
) -> crate::syntax::DiagnosticProof {
    crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::PunctuationConflict,
        crate::syntax::SyntaxConfidence::Strong,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_pronoun",
        ctx.tokens()[evidence.relative_index].text,
        Some(ctx.tokens()[evidence.relative_index].span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "relative_predicate",
        ctx.tokens()[evidence.predicate_index].text,
        Some(ctx.tokens()[evidence.predicate_index].span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "main_predicate",
        ctx.tokens()[main_predicate_index].text,
        Some(ctx.tokens()[main_predicate_index].span),
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "relative_clause_closing_comma_expanded".to_owned(),
        expected: vec![",".to_owned()],
        observed: vec!["missing".to_owned()],
        span,
    })
}
