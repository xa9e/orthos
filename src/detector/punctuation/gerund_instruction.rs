fn initial_gerund_comma_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let words = ctx.word_tokens();
    let mut out = Vec::new();
    for sentence in ctx.analysis.sentences().iter().copied() {
        let sentence_words = words
            .iter()
            .filter(|token| sentence.start <= token.span.start && token.span.end <= sentence.end)
            .skip_while(|token| {
                matches!(token.text, "-" | "*" | "+")
                    && is_markdown_fragment_line_at(ctx.text, token.span.start)
            })
            .collect::<Vec<_>>();
        let Some(first) = sentence_words.first() else {
            continue;
        };
        if !token_is_proven_gerund(ctx, first)
            || initial_gerund_phrase_is_known_lexicalized(&sentence_words)
            || ctx.analysis.span_overlaps_grammar_opaque(first.span)
        {
            continue;
        }
        let Some((boundary_before, predicate, subject)) =
            proven_initial_gerund_boundary(ctx, &sentence_words)
        else {
            continue;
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
        let covered = Span::new(first.span.start, predicate.span.end);
        if ctx.analysis.span_overlaps_grammar_opaque(covered) {
            continue;
        }
        let candidate = Span::new(previous.span.end, boundary_before.span.start);
        let mut proof = crate::syntax::DiagnosticProof::new(
            crate::syntax::DiagnosticProofKind::PunctuationConflict,
            crate::syntax::SyntaxConfidence::Strong,
        )
        .with_fact(crate::syntax::DiagnosticFact::new(
            "initial_gerund",
            first.text,
            Some(first.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "main_predicate",
            predicate.text,
            Some(predicate.span),
        ));
        if let Some(subject) = subject {
            proof = proof.with_fact(crate::syntax::DiagnosticFact::new(
                "main_subject",
                subject.text,
                Some(subject.span),
            ));
        }
        proof = proof.with_conflict(crate::syntax::DiagnosticConflict {
            kind: "missing_comma_after_initial_gerund_phrase".to_owned(),
            expected: vec!["comma after gerund phrase".to_owned()],
            observed: vec!["whitespace only".to_owned()],
            span: candidate,
        });
        let mut issue = mk_issue(
            rule,
            ctx,
            candidate,
            message.to_owned(),
            Some(", ".to_owned()),
        );
        issue.proof = Some(proof);
        out.push(issue);
    }
    Ok(out)
}

fn proven_initial_gerund_boundary<'a>(
    ctx: &DetectorContext<'a>,
    words: &[&Token<'a>],
) -> Option<(Token<'a>, Token<'a>, Option<Token<'a>>)> {
    let first = *words.first()?;
    let first_token_index = detector_token_index(ctx, first)?;

    if let Some(predicate) = words.iter().skip(1).take(8).find(|token| {
        token_is_proven_instruction_predicate(ctx, token)
            && detector_token_index(ctx, token).is_some_and(|predicate_index| {
                ctx.fact_store()
                    .clause_boundaries()
                    .blockers_between_tokens(first_token_index, predicate_index)
                    .is_empty()
            })
    }) {
        return Some(((*predicate).clone(), (*predicate).clone(), None));
    }

    ctx.fact_store()
        .clause_cores()
        .iter()
        .filter(|core| {
            core.is_actionable()
                && core.is_finite_verbal()
                && token_is_strict_nominative_subject(ctx, &core.subject.token)
        })
        .filter_map(|core| {
            let predicate_position = sentence_word_position(words, &core.predicate.token)?;
            if predicate_position == 0 || predicate_position > 10 {
                return None;
            }
            let subject_position = sentence_word_position(words, &core.subject.token)?;
            if subject_position == 0 {
                return None;
            }
            let (boundary_before, boundary_token_index) =
                if core.subject.token.span.start < core.predicate.token.span.start {
                    (core.subject.token.clone(), core.subject.token_index.get())
                } else {
                    (
                        core.predicate.token.clone(),
                        core.predicate.token_index.get(),
                    )
                };
            if !ctx
                .fact_store()
                .clause_boundaries()
                .blockers_between_tokens(first_token_index, boundary_token_index)
                .is_empty()
            {
                return None;
            }
            Some((
                boundary_before,
                core.predicate.token.clone(),
                Some(core.subject.token.clone()),
            ))
        })
        .min_by_key(|(boundary_before, predicate, _)| {
            (boundary_before.span.start, predicate.span.start)
        })
}

fn detector_token_index(ctx: &DetectorContext<'_>, token: &Token<'_>) -> Option<usize> {
    ctx.tokens()
        .iter()
        .position(|candidate| candidate.span == token.span)
}

fn sentence_word_position(words: &[&Token<'_>], token: &Token<'_>) -> Option<usize> {
    words
        .iter()
        .position(|candidate| candidate.span == token.span)
}

fn initial_gerund_phrase_is_known_lexicalized(words: &[&Token<'_>]) -> bool {
    let [first, second, ..] = words else {
        return false;
    };
    let first = first.text.to_lowercase();
    let second = second.text.to_lowercase();
    matches!(
        (first.as_str(), second.as_str()),
        ("сломя", "голову") | ("спустя", "рукава")
    )
}

fn token_is_proven_gerund(ctx: &DetectorContext<'_>, token: &Token<'_>) -> bool {
    let analyses = crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned());
    !analyses.is_empty()
        && analyses
            .iter()
            .all(|analysis| analysis.pos == PartOfSpeech::Gerund)
}

fn token_is_proven_instruction_predicate(ctx: &DetectorContext<'_>, token: &Token<'_>) -> bool {
    let analyses = crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned());
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            analysis.pos == PartOfSpeech::Verb
                && matches!(
                    analysis.features.verb_form,
                    None | Some(crate::morph::VerbForm::Finite)
                )
                && analysis.features.mood == Some(crate::morph::Mood::Imperative)
                && analysis.features.person == Some(crate::morph::Person::Second)
        })
}

fn token_is_strict_nominative_subject(ctx: &DetectorContext<'_>, token: &Token<'_>) -> bool {
    let analyses = crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned());
    let nominal = analyses
        .iter()
        .filter(|analysis| matches!(analysis.pos, PartOfSpeech::Noun | PartOfSpeech::Pronoun))
        .collect::<Vec<_>>();
    !nominal.is_empty()
        && nominal
            .iter()
            .all(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative))
}

fn subject_agrees_with_predicate(
    ctx: &DetectorContext<'_>,
    subject: &Token<'_>,
    predicate: &Token<'_>,
) -> bool {
    let subjects = ctx.morph.analyze(subject.text);
    let predicates = ctx.morph.analyze(predicate.text);
    subjects.iter().any(|subject| {
        predicates.iter().any(|predicate| {
            crate::morph::subject_predicate_agreement_check(subject, predicate).compatibility
                == crate::morph::MorphCompatibility::Compatible
        })
    })
}

fn gerund_clause_comma_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let tokens = ctx.tokens();
    let mut out = Vec::new();

    for sentence in ctx.analysis.sentences().iter().copied() {
        let sentence_words = tokens
            .iter()
            .enumerate()
            .filter(|(_, token)| {
                token.kind == TokenKind::Word
                    && sentence.start <= token.span.start
                    && token.span.end <= sentence.end
            })
            .map(|(index, _)| index)
            .collect::<Vec<_>>();

        for (word_position, gerund_index) in sentence_words.iter().copied().enumerate() {
            // The existing initial_gerund_comma_basic seed owns preposed constructions.
            if word_position == 0
                || !token_is_proven_gerund(ctx, &tokens[gerund_index])
                || gerund_use_is_known_non_detached(tokens, &sentence_words, word_position)
                || ctx
                    .analysis
                    .span_overlaps_grammar_opaque(tokens[gerund_index].span)
            {
                continue;
            }

            if let Some(issue) = missing_medial_gerund_opening_comma(
                rule,
                ctx,
                message,
                gerund_index,
                sentence.end,
            ) {
                out.push(issue);
                continue;
            }
            if let Some(issue) = missing_medial_gerund_closing_comma(
                rule,
                ctx,
                message,
                gerund_index,
                sentence.end,
            ) {
                out.push(issue);
                continue;
            }
            if let Some(issue) = missing_postposed_gerund_opening_comma(
                rule,
                ctx,
                message,
                gerund_index,
                &sentence_words,
                word_position,
                Span::new(sentence.start, sentence.end),
            ) {
                out.push(issue);
            }
        }
    }

    Ok(out)
}

fn missing_medial_gerund_opening_comma(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
    gerund_index: usize,
    sentence_end: usize,
) -> Option<Issue> {
    let tokens = ctx.tokens();
    let subject_index = previous_non_whitespace_token(tokens, gerund_index)?;
    if tokens[subject_index].kind != TokenKind::Word
        || !token_is_strict_nominative_subject(ctx, &tokens[subject_index])
    {
        return None;
    }
    let predicate_index = proven_medial_main_predicate(
        ctx,
        subject_index,
        gerund_index,
        sentence_end,
    )?;
    let closing_comma = previous_non_whitespace_token(tokens, predicate_index)?;
    if tokens[closing_comma].kind != TokenKind::Punctuation
        || tokens[closing_comma].text != ","
    {
        return None;
    }
    let phrase_end = previous_non_whitespace_token(tokens, closing_comma)?;
    if phrase_end < gerund_index
        || tokens[phrase_end].kind != TokenKind::Word
        || !simple_gerund_phrase_segment(ctx, gerund_index, phrase_end)
    {
        return None;
    }

    let gap = Span::new(tokens[subject_index].span.end, tokens[gerund_index].span.start);
    if !comma_insertion_gap(ctx.text, gap) {
        return None;
    }
    let covered = Span::new(
        tokens[subject_index].span.start,
        tokens[predicate_index].span.end,
    );
    if ctx.analysis.span_overlaps_grammar_opaque(covered) {
        return None;
    }

    Some(gerund_comma_issue(
        rule,
        ctx,
        message,
        GerundCommaEvidence {
            gap,
            gerund_index,
            subject_index,
            predicate_index,
            position: "medial",
            boundary: "opening",
        },
    ))
}

fn missing_medial_gerund_closing_comma(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
    gerund_index: usize,
    sentence_end: usize,
) -> Option<Issue> {
    let tokens = ctx.tokens();
    let opening_comma = previous_non_whitespace_token(tokens, gerund_index)?;
    if tokens[opening_comma].kind != TokenKind::Punctuation
        || tokens[opening_comma].text != ","
    {
        return None;
    }
    let subject_index = previous_non_whitespace_token(tokens, opening_comma)?;
    if tokens[subject_index].kind != TokenKind::Word
        || !token_is_strict_nominative_subject(ctx, &tokens[subject_index])
    {
        return None;
    }
    let predicate_index = proven_medial_main_predicate(
        ctx,
        subject_index,
        gerund_index,
        sentence_end,
    )?;
    let phrase_end = previous_non_whitespace_token(tokens, predicate_index)?;
    if phrase_end < gerund_index
        || tokens[phrase_end].kind != TokenKind::Word
        || !simple_gerund_phrase_segment(ctx, gerund_index, phrase_end)
    {
        return None;
    }

    let gap = Span::new(tokens[phrase_end].span.end, tokens[predicate_index].span.start);
    if !comma_insertion_gap(ctx.text, gap) {
        return None;
    }
    let covered = Span::new(
        tokens[subject_index].span.start,
        tokens[predicate_index].span.end,
    );
    if ctx.analysis.span_overlaps_grammar_opaque(covered) {
        return None;
    }

    Some(gerund_comma_issue(
        rule,
        ctx,
        message,
        GerundCommaEvidence {
            gap,
            gerund_index,
            subject_index,
            predicate_index,
            position: "medial",
            boundary: "closing",
        },
    ))
}

fn missing_postposed_gerund_opening_comma(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
    gerund_index: usize,
    sentence_words: &[usize],
    gerund_word_position: usize,
    sentence: Span,
) -> Option<Issue> {
    let tokens = ctx.tokens();
    let (subject_index, predicate_index) =
        proven_postposed_gerund_main_core(ctx, gerund_index, sentence.start, sentence.end)?;

    let previous = previous_non_whitespace_token(tokens, gerund_index)?;
    if tokens[previous].kind != TokenKind::Word
        || !postposed_main_to_gerund_context_is_simple(ctx, subject_index, predicate_index, gerund_index)
        || !postposed_gerund_tail_is_bounded(
            ctx,
            sentence_words,
            gerund_word_position,
            gerund_index,
            sentence.end,
        )
    {
        return None;
    }

    let gap = Span::new(tokens[previous].span.end, tokens[gerund_index].span.start);
    if !comma_insertion_gap(ctx.text, gap) {
        return None;
    }
    let last_word_index = sentence_words.last().copied()?;
    let covered = Span::new(
        tokens[subject_index]
            .span
            .start
            .min(tokens[predicate_index].span.start),
        tokens[last_word_index].span.end,
    );
    if ctx.analysis.span_overlaps_grammar_opaque(covered) {
        return None;
    }

    Some(gerund_comma_issue(
        rule,
        ctx,
        message,
        GerundCommaEvidence {
            gap,
            gerund_index,
            subject_index,
            predicate_index,
            position: "postposed",
            boundary: "opening",
        },
    ))
}

fn proven_medial_main_predicate(
    ctx: &DetectorContext<'_>,
    subject_index: usize,
    gerund_index: usize,
    sentence_end: usize,
) -> Option<usize> {
    let tokens = ctx.tokens();
    ctx.fact_store()
        .predicate_cores()
        .iter()
        .filter(|core| core.is_actionable() && core.is_finite_verbal())
        .filter_map(|core| {
            let predicate_index = core.predicate.token_index.get();
            (gerund_index < predicate_index
                && core.predicate.token.span.end <= sentence_end
                && word_tokens_between(tokens, gerund_index, predicate_index) <= 8
                && ctx
                    .fact_store()
                    .clause_boundaries()
                    .blockers_between_tokens(subject_index, predicate_index)
                    .is_empty()
                && subject_agrees_with_predicate(
                    ctx,
                    &tokens[subject_index],
                    &tokens[predicate_index],
                ))
            .then_some(predicate_index)
        })
        .min()
}

fn proven_postposed_gerund_main_core(
    ctx: &DetectorContext<'_>,
    gerund_index: usize,
    sentence_start: usize,
    sentence_end: usize,
) -> Option<(usize, usize)> {
    let tokens = ctx.tokens();
    ctx.fact_store()
        .clause_cores()
        .iter()
        .filter(|core| {
            core.is_actionable()
                && core.is_finite_verbal()
                && token_is_strict_nominative_subject(ctx, &core.subject.token)
        })
        .filter_map(|core| {
            let subject_index = core.subject.token_index.get();
            let predicate_index = core.predicate.token_index.get();
            let rightmost_main = subject_index.max(predicate_index);
            if rightmost_main >= gerund_index
                || core.subject.token.span.start < sentence_start
                || core.predicate.token.span.end > sentence_end
                || word_tokens_between(tokens, rightmost_main, gerund_index) > 8
                || !ctx
                    .fact_store()
                    .clause_boundaries()
                    .blockers_between_tokens(subject_index, gerund_index)
                    .is_empty()
            {
                return None;
            }
            Some((subject_index, predicate_index))
        })
        .min_by_key(|(subject_index, predicate_index)| {
            gerund_index - (*subject_index).max(*predicate_index)
        })
}

fn postposed_main_to_gerund_context_is_simple(
    ctx: &DetectorContext<'_>,
    subject_index: usize,
    predicate_index: usize,
    gerund_index: usize,
) -> bool {
    let tokens = ctx.tokens();
    let start = subject_index.max(predicate_index) + 1;
    for (index, token) in tokens.iter().enumerate().take(gerund_index).skip(start) {
        match token.kind {
            TokenKind::Whitespace | TokenKind::Number => {}
            TokenKind::Punctuation => {
                if token
                    .text
                    .chars()
                    .any(|ch| matches!(ch, ',' | ';' | ':' | '—' | '-'))
                {
                    return false;
                }
            }
            TokenKind::Word => {
                if crate::syntax::is_coordination_conjunction(token.text)
                    || actionable_finite_predicate_at(ctx, index)
                {
                    return false;
                }
            }
            TokenKind::Other => return false,
        }
    }
    true
}

fn postposed_gerund_tail_is_bounded(
    ctx: &DetectorContext<'_>,
    sentence_words: &[usize],
    gerund_word_position: usize,
    gerund_index: usize,
    sentence_end: usize,
) -> bool {
    let tokens = ctx.tokens();
    let dependent_words = sentence_words.len().saturating_sub(gerund_word_position + 1);
    if dependent_words > 8
        || (dependent_words == 0 && !token_is_proven_perfective_gerund(ctx, &tokens[gerund_index]))
    {
        return false;
    }
    if sentence_words
        .iter()
        .copied()
        .skip(gerund_word_position + 1)
        .any(|index| {
            actionable_finite_predicate_at(ctx, index)
                || token_is_proven_gerund(ctx, &tokens[index])
        })
    {
        return false;
    }
    if let Some(last_word) = sentence_words.last().copied()
        && !ctx
            .fact_store()
            .clause_boundaries()
            .blockers_between_tokens(gerund_index, last_word)
            .is_empty()
    {
        return false;
    }

    for token in tokens.iter().skip(gerund_index + 1) {
        if token.span.start >= sentence_end {
            break;
        }
        if token.kind == TokenKind::Punctuation
            && token
                .text
                .chars()
                .any(|ch| matches!(ch, ',' | ';' | ':' | '—' | '-'))
        {
            return false;
        }
    }
    true
}

fn simple_gerund_phrase_segment(
    ctx: &DetectorContext<'_>,
    gerund_index: usize,
    phrase_end: usize,
) -> bool {
    let tokens = ctx.tokens();
    if phrase_end < gerund_index
        || word_tokens_between_inclusive(tokens, gerund_index, phrase_end) > 8
        || !ctx
            .fact_store()
            .clause_boundaries()
            .blockers_between_tokens(gerund_index, phrase_end)
            .is_empty()
    {
        return false;
    }
    for (index, token) in tokens
        .iter()
        .enumerate()
        .take(phrase_end + 1)
        .skip(gerund_index)
    {
        match token.kind {
            TokenKind::Whitespace | TokenKind::Number => {}
            TokenKind::Word => {
                if index != gerund_index
                    && (actionable_finite_predicate_at(ctx, index)
                        || token_is_proven_gerund(ctx, token))
                {
                    return false;
                }
            }
            TokenKind::Punctuation | TokenKind::Other => return false,
        }
    }
    true
}

fn actionable_finite_predicate_at(ctx: &DetectorContext<'_>, token_index: usize) -> bool {
    ctx.fact_store().predicate_cores().iter().any(|core| {
        core.predicate.token_index.get() == token_index
            && core.is_actionable()
            && core.is_finite_verbal()
    })
}

fn word_tokens_between(tokens: &[Token<'_>], left: usize, right: usize) -> usize {
    let (start, end) = if left <= right {
        (left + 1, right)
    } else {
        (right + 1, left)
    };
    tokens[start..end]
        .iter()
        .filter(|token| token.kind == TokenKind::Word)
        .count()
}

fn word_tokens_between_inclusive(tokens: &[Token<'_>], left: usize, right: usize) -> usize {
    tokens[left..=right]
        .iter()
        .filter(|token| token.kind == TokenKind::Word)
        .count()
}

fn comma_insertion_gap(text: &str, gap: Span) -> bool {
    gap.start < gap.end
        && !text[gap.start..gap.end].contains(['\n', '\r'])
        && text[gap.start..gap.end].chars().all(char::is_whitespace)
}

fn token_is_proven_perfective_gerund(ctx: &DetectorContext<'_>, token: &Token<'_>) -> bool {
    let analyses = crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned());
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            analysis.pos == PartOfSpeech::Gerund
                && analysis.features.aspect == Some(crate::morph::Aspect::Perfective)
        })
}

fn gerund_use_is_known_non_detached(
    tokens: &[Token<'_>],
    sentence_words: &[usize],
    gerund_word_position: usize,
) -> bool {
    let current = lower_ru(tokens[sentence_words[gerund_word_position]].text);
    let previous = gerund_word_position
        .checked_sub(1)
        .map(|position| lower_ru(tokens[sentence_words[position]].text));
    let next = sentence_words
        .get(gerund_word_position + 1)
        .map(|index| lower_ru(tokens[*index].text));
    let next2 = sentence_words
        .get(gerund_word_position + 2)
        .map(|index| lower_ru(tokens[*index].text));

    // Negated gerunds need the left boundary before "не", not immediately before the
    // gerund.  More importantly, many postposed "не + gerund" strings are adverbial.
    if previous.as_deref() == Some("не") {
        return true;
    }

    if matches!(
        current.as_str(),
        "молча"
            | "стоя"
            | "сидя"
            | "лежа"
            | "лёжа"
            | "шутя"
            | "нехотя"
            | "спеша"
            | "крадучись"
            | "играючи"
            | "припеваючи"
    ) {
        return true;
    }

    matches!(
        (current.as_str(), next.as_deref(), next2.as_deref()),
        ("сломя", Some("голову"), _)
            | ("спустя", Some("рукава"), _)
            | ("засучив", Some("рукава"), _)
            | ("скрепя", Some("сердце"), _)
            | ("очертя", Some("голову"), _)
            | ("положа", Some("руку"), Some("на"))
            | ("начиная", Some("с"), _)
            | ("исходя", Some("из"), _)
            | ("судя", Some("по"), _)
    )
}

#[derive(Clone, Copy)]
struct GerundCommaEvidence {
    gap: Span,
    gerund_index: usize,
    subject_index: usize,
    predicate_index: usize,
    position: &'static str,
    boundary: &'static str,
}

fn gerund_comma_issue(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
    evidence: GerundCommaEvidence,
) -> Issue {
    let tokens = ctx.tokens();
    let gerund = &tokens[evidence.gerund_index];
    let subject = &tokens[evidence.subject_index];
    let predicate = &tokens[evidence.predicate_index];
    let gap = evidence.gap;
    let position = evidence.position;
    let boundary = evidence.boundary;
    let original_gap = &ctx.text[gap.start..gap.end];
    let mut issue = mk_issue(
        rule,
        ctx,
        gap,
        message.to_owned(),
        Some(format!(",{original_gap}")),
    );
    issue.proof = Some(
        crate::syntax::DiagnosticProof::new(
            crate::syntax::DiagnosticProofKind::PunctuationConflict,
            crate::syntax::SyntaxConfidence::Strong,
        )
        .with_fact(crate::syntax::DiagnosticFact::new(
            "gerund",
            gerund.text,
            Some(gerund.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "main_subject",
            subject.text,
            Some(subject.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "main_predicate",
            predicate.text,
            Some(predicate.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "gerund_position",
            position,
            None,
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "gerund_boundary",
            boundary,
            None,
        ))
        .with_conflict(crate::syntax::DiagnosticConflict {
            kind: format!("missing_{boundary}_comma_for_{position}_gerund_clause"),
            expected: vec!["comma".to_owned()],
            observed: vec!["whitespace only".to_owned()],
            span: gap,
        }),
    );
    issue
}
