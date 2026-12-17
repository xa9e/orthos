#[derive(Debug, Clone, Copy, Eq, PartialEq)]
enum IntroductoryBoundaryState {
    Present(Span),
    Missing(Span),
    Blocked,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
enum IntroductoryMarkerRole {
    Introductory,
    HoweverConjunction,
    Skip,
}

fn introductory_parenthetical_punctuation_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    phrases: &[String],
    initial_phrases: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let phrase_specs = introductory_phrase_specs(phrases);
    let initial_phrases = initial_phrases
        .iter()
        .map(|phrase| lower_ru(phrase))
        .collect::<HashSet<_>>();
    let sentences = ctx.analysis.sentences();
    let words = ctx.word_tokens();
    let mut out = Vec::new();

    for sentence in sentences.iter().copied() {
        let sentence_words = words
            .iter()
            .filter(|word| word.span.start >= sentence.start && word.span.end <= sentence.end)
            .collect::<Vec<_>>();
        let mut word_index = 0usize;
        while word_index < sentence_words.len() {
            let Some((canonical, word_count)) =
                phrase_specs.iter().find_map(|(canonical, parts)| {
                    introductory_phrase_matches_at(ctx, &sentence_words, word_index, parts)
                        .then_some((canonical.as_str(), parts.len()))
                })
            else {
                word_index += 1;
                continue;
            };
            let first = sentence_words[word_index];
            let last = sentence_words[word_index + word_count - 1];
            let marker_span = Span::new(first.span.start, last.span.end);
            if ctx.analysis.span_overlaps_technical(marker_span)
                || ctx.analysis.span_overlaps_grammar_opaque(marker_span)
                || is_inside_punctuation_safe_zone(ctx.text, marker_span.start)
            {
                word_index += word_count;
                continue;
            }

            let previous = word_index
                .checked_sub(1)
                .and_then(|index| sentence_words.get(index))
                .copied();
            let next = sentence_words.get(word_index + word_count).copied();
            let opening = previous.map(|word| {
                introductory_boundary_state(ctx.text, word.span.end, marker_span.start)
            });
            let closing = next.map(|word| {
                introductory_boundary_state(ctx.text, marker_span.end, word.span.start)
            });
            let is_initial = previous.is_none();
            let is_final = next.is_none();

            let role = introductory_marker_role(
                ctx,
                canonical,
                marker_span,
                sentence.start,
                sentence.end,
                previous,
                next,
                opening,
                closing,
            );

            match role {
                IntroductoryMarkerRole::Skip => {}
                IntroductoryMarkerRole::HoweverConjunction => {
                    if let Some(IntroductoryBoundaryState::Missing(span)) = opening {
                        out.push(introductory_marker_issue(
                            rule,
                            ctx,
                            span,
                            canonical,
                            "conjunction_opening",
                            "comma before adversative conjunction",
                            "whitespace only",
                            Some(", ".to_owned()),
                            message,
                        ));
                    }
                    if let Some(IntroductoryBoundaryState::Present(comma_span)) = closing
                        && !however_comma_can_open_following_parenthetical(ctx, next, comma_span)
                    {
                        out.push(introductory_marker_issue(
                            rule,
                            ctx,
                            comma_span,
                            canonical,
                            "conjunction_closing",
                            "no comma after adversative conjunction",
                            "comma",
                            Some(String::new()),
                            message,
                        ));
                    }
                }
                IntroductoryMarkerRole::Introductory => {
                    if is_initial && !initial_phrases.contains(canonical) {
                        word_index += word_count;
                        continue;
                    }
                    if !is_initial
                        && let Some(IntroductoryBoundaryState::Missing(span)) = opening
                    {
                        out.push(introductory_marker_issue(
                            rule,
                            ctx,
                            span,
                            canonical,
                            "opening",
                            "opening comma before parenthetical marker",
                            "whitespace only",
                            Some(", ".to_owned()),
                            message,
                        ));
                    }
                    if !is_final
                        && let Some(IntroductoryBoundaryState::Missing(span)) = closing
                    {
                        out.push(introductory_marker_issue(
                            rule,
                            ctx,
                            span,
                            canonical,
                            "closing",
                            "closing comma after parenthetical marker",
                            "whitespace only",
                            Some(", ".to_owned()),
                            message,
                        ));
                    }
                }
            }
            word_index += word_count;
        }
    }

    out.sort_by_key(|issue| (issue.span.start, issue.span.end, issue.rule_id.clone()));
    out.dedup_by_key(|issue| (issue.span.start, issue.span.end, issue.rule_id.clone()));
    Ok(out)
}

fn introductory_phrase_specs(phrases: &[String]) -> Vec<(String, Vec<String>)> {
    let mut specs = phrases
        .iter()
        .filter_map(|phrase| {
            let canonical = lower_ru(phrase.trim());
            let parts = canonical
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>();
            (!parts.is_empty()).then_some((canonical, parts))
        })
        .collect::<Vec<_>>();
    specs.sort_by(|left, right| {
        right
            .1
            .len()
            .cmp(&left.1.len())
            .then_with(|| left.0.cmp(&right.0))
    });
    specs
}

fn introductory_phrase_matches_at(
    ctx: &DetectorContext<'_>,
    sentence_words: &[&Token<'_>],
    start: usize,
    parts: &[String],
) -> bool {
    if start + parts.len() > sentence_words.len() {
        return false;
    }
    for (offset, expected) in parts.iter().enumerate() {
        let token = sentence_words[start + offset];
        if lower_ru(token.text) != *expected {
            return false;
        }
        if offset > 0 {
            let previous = sentence_words[start + offset - 1];
            let gap = &ctx.text[previous.span.end..token.span.start];
            if gap.is_empty() || !gap.chars().all(|ch| matches!(ch, ' ' | '\t')) {
                return false;
            }
        }
    }
    true
}

fn introductory_boundary_state(text: &str, start: usize, end: usize) -> IntroductoryBoundaryState {
    if start > end
        || end > text.len()
        || !text.is_char_boundary(start)
        || !text.is_char_boundary(end)
    {
        return IntroductoryBoundaryState::Blocked;
    }
    let gap = &text[start..end];
    if gap.contains(['\n', '\r']) {
        return IntroductoryBoundaryState::Blocked;
    }
    let trimmed = gap.trim_matches([' ', '\t']);
    if trimmed.is_empty() {
        return if start < end {
            IntroductoryBoundaryState::Missing(Span::new(start, end))
        } else {
            IntroductoryBoundaryState::Blocked
        };
    }
    if trimmed == "," {
        let relative = gap.find(',').expect("trimmed comma exists");
        return IntroductoryBoundaryState::Present(Span::new(
            start + relative,
            start + relative + 1,
        ));
    }
    IntroductoryBoundaryState::Blocked
}

#[allow(clippy::too_many_arguments)]
fn introductory_marker_role(
    ctx: &DetectorContext<'_>,
    canonical: &str,
    marker_span: Span,
    sentence_start: usize,
    sentence_end: usize,
    previous: Option<&Token<'_>>,
    next: Option<&Token<'_>>,
    opening: Option<IntroductoryBoundaryState>,
    closing: Option<IntroductoryBoundaryState>,
) -> IntroductoryMarkerRole {
    let comma_evidence = matches!(opening, Some(IntroductoryBoundaryState::Present(_)))
        || matches!(closing, Some(IntroductoryBoundaryState::Present(_)));

    if canonical == "однако" {
        if previous.is_none() {
            return IntroductoryMarkerRole::Skip;
        }
        if however_is_clause_conjunction(
            ctx,
            marker_span,
            sentence_start,
            sentence_end,
            previous,
            next,
            opening,
        ) {
            return IntroductoryMarkerRole::HoweverConjunction;
        }
        if comma_evidence
            || marker_splits_subject_from_predicate(ctx, marker_span, previous, sentence_end)
        {
            return IntroductoryMarkerRole::Introductory;
        }
        return IntroductoryMarkerRole::Skip;
    }

    if canonical == "таким образом" {
        // In "настройте таким образом, чтобы ..." the comma can introduce
        // a subordinate clause, not close a parenthetical. It cannot by
        // itself justify inserting another comma before the manner phrase.
        if matches!(closing, Some(IntroductoryBoundaryState::Present(_)))
            && next.is_some_and(|word| {
                matches!(lower_ru(word.text).as_str(), "чтобы" | "чтоб" | "что" | "как")
            })
        {
            return IntroductoryMarkerRole::Skip;
        }
        return if comma_evidence {
            IntroductoryMarkerRole::Introductory
        } else {
            IntroductoryMarkerRole::Skip
        };
    }

    if canonical == "наконец" {
        let looks_temporal_subject_predicate = next.is_some_and(|token| {
            token_may_be_nominative(ctx, token)
                && predicate_after_marker(ctx, marker_span, sentence_end)
        });
        let sentence_initial_enumeration = previous.is_none()
            && !looks_temporal_subject_predicate
            && has_enumeration_signal_before(ctx.text, marker_span.start);
        return if comma_evidence || sentence_initial_enumeration {
            IntroductoryMarkerRole::Introductory
        } else {
            IntroductoryMarkerRole::Skip
        };
    }

    if marker_is_predicate_like_ordinary_use(
        ctx,
        canonical,
        marker_span,
        previous,
        next,
        sentence_start,
        sentence_end,
    ) {
        return IntroductoryMarkerRole::Skip;
    }

    if previous.is_none() {
        return IntroductoryMarkerRole::Introductory;
    }
    if next.is_none() {
        return if predicate_before_marker(ctx, marker_span, sentence_start) {
            IntroductoryMarkerRole::Introductory
        } else {
            IntroductoryMarkerRole::Skip
        };
    }
    if comma_evidence
        || marker_splits_subject_from_predicate(ctx, marker_span, previous, sentence_end)
        || predicate_before_marker(ctx, marker_span, sentence_start)
    {
        IntroductoryMarkerRole::Introductory
    } else {
        IntroductoryMarkerRole::Skip
    }
}

fn marker_is_predicate_like_ordinary_use(
    ctx: &DetectorContext<'_>,
    canonical: &str,
    marker_span: Span,
    previous: Option<&Token<'_>>,
    next: Option<&Token<'_>>,
    sentence_start: usize,
    sentence_end: usize,
) -> bool {
    if !matches!(canonical, "вероятно" | "конечно" | "безусловно") {
        return false;
    }
    let marker_is_known_predicate = ctx.fact_store().predicate_cores().iter().any(|core| {
        core.is_actionable()
            && marker_span.start <= core.predicate.token.span.start
            && core.predicate.token.span.end <= marker_span.end
    });
    if marker_is_known_predicate {
        return true;
    }
    if next.is_none()
        && previous.is_some()
        && !predicate_before_marker(ctx, marker_span, sentence_start)
    {
        return true;
    }
    if previous.is_none()
        && let Some(right) = next
    {
        return token_may_be_nominative(ctx, right)
            && !predicate_after_marker(ctx, marker_span, sentence_end);
    }
    false
}

fn marker_splits_subject_from_predicate(
    ctx: &DetectorContext<'_>,
    marker_span: Span,
    previous: Option<&Token<'_>>,
    sentence_end: usize,
) -> bool {
    previous.is_some_and(|token| token_may_be_nominative(ctx, token))
        && predicate_after_marker(ctx, marker_span, sentence_end)
}

fn predicate_before_marker(
    ctx: &DetectorContext<'_>,
    marker_span: Span,
    sentence_start: usize,
) -> bool {
    ctx.fact_store().predicate_cores().iter().any(|core| {
        core.is_actionable()
            && core.predicate.token.span.start >= sentence_start
            && core.predicate.token.span.end <= marker_span.start
    })
}

fn predicate_after_marker(
    ctx: &DetectorContext<'_>,
    marker_span: Span,
    sentence_end: usize,
) -> bool {
    ctx.fact_store().predicate_cores().iter().any(|core| {
        core.is_actionable()
            && core.predicate.token.span.start >= marker_span.end
            && core.predicate.token.span.end <= sentence_end
    })
}

fn token_may_be_nominative(ctx: &DetectorContext<'_>, token: &Token<'_>) -> bool {
    crate::morph::prefer_project_analyses(ctx.analysis.raw_surface_readings(token.text).into_owned())
        .iter()
        .any(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative))
}

fn however_is_clause_conjunction(
    ctx: &DetectorContext<'_>,
    marker_span: Span,
    sentence_start: usize,
    sentence_end: usize,
    previous: Option<&Token<'_>>,
    next: Option<&Token<'_>>,
    opening: Option<IntroductoryBoundaryState>,
) -> bool {
    let Some(previous) = previous else {
        return false;
    };
    if next.is_none() || however_follows_clause_linker(previous) {
        return false;
    }
    if adversative_a_has_predicates_on_both_sides(ctx, sentence_start, sentence_end, marker_span) {
        return true;
    }
    matches!(opening, Some(IntroductoryBoundaryState::Present(_)))
        && predicate_before_marker(ctx, marker_span, sentence_start)
        && next.is_some_and(|token| token_may_be_nominative(ctx, token))
        && ctx
            .word_tokens()
            .iter()
            .filter(|word| word.span.start >= marker_span.end && word.span.end <= sentence_end)
            .take(3)
            .count()
            >= 2
}

fn however_follows_clause_linker(previous: &Token<'_>) -> bool {
    matches!(
        lower_ru(previous.text).as_str(),
        "и"
            | "а"
            | "но"
            | "зато"
            | "или"
            | "либо"
            | "что"
            | "чтобы"
            | "если"
            | "когда"
            | "хотя"
            | "как"
    )
}

fn however_comma_can_open_following_parenthetical(
    ctx: &DetectorContext<'_>,
    next: Option<&Token<'_>>,
    comma_span: Span,
) -> bool {
    let Some(next) = next else {
        return false;
    };
    if ctx.text[comma_span.end..next.span.start].contains(['\n', '\r']) {
        return true;
    }
    if matches!(
        lower_ru(next.text).as_str(),
        "например"
            | "вероятно"
            | "по-видимому"
            | "во-первых"
            | "во-вторых"
            | "конечно"
            | "безусловно"
            | "как"
            | "по"
            | "судя"
    ) {
        return true;
    }

    let Some(sentence) = ctx.analysis.sentence_containing(Span::new(next.span.start, next.span.end))
    else {
        return true;
    };
    let lookahead_end = ctx
        .word_tokens()
        .iter()
        .filter(|word| word.span.start >= next.span.start && word.span.end <= sentence.end)
        .take(5)
        .last()
        .map_or(sentence.end, |word| word.span.end);
    next.span.end <= lookahead_end
        && ctx.text[next.span.end..lookahead_end].contains(',')
}

fn has_enumeration_signal_before(text: &str, offset: usize) -> bool {
    if offset > text.len() || !text.is_char_boundary(offset) {
        return false;
    }
    let prefix = &text[..offset];
    let paragraph_start = prefix.rfind("\n\n").map_or(0, |index| index + 2);
    let paragraph = lower_ru(&prefix[paragraph_start..]);
    let Some(first) = paragraph.rfind("во-первых") else {
        return false;
    };
    let Some(second) = paragraph.rfind("во-вторых") else {
        return false;
    };
    first < second
}

#[allow(clippy::too_many_arguments)]
fn introductory_marker_issue(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    span: Span,
    canonical: &str,
    boundary: &str,
    expected: &str,
    observed: &str,
    replacement: Option<String>,
    message: &str,
) -> Issue {
    let mut issue = mk_issue(rule, ctx, span, message.to_owned(), replacement);
    issue.proof = Some(
        crate::syntax::DiagnosticProof::new(
            crate::syntax::DiagnosticProofKind::PunctuationConflict,
            crate::syntax::SyntaxConfidence::Strong,
        )
        .with_fact(crate::syntax::DiagnosticFact::new(
            "introductory_marker",
            canonical,
            None,
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "marker_boundary",
            boundary,
            Some(span),
        ))
        .with_conflict(crate::syntax::DiagnosticConflict {
            kind: "introductory_parenthetical_punctuation".to_owned(),
            expected: vec![expected.to_owned()],
            observed: vec![observed.to_owned()],
            span,
        }),
    );
    issue
}
