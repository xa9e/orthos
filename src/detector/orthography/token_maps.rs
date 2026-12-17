fn mixed_alphabet_word_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for token in ctx.word_tokens() {
        if crate::technical::is_concatenated_technical_abbreviation_word(token.text)
            || !has_cyrillic(token.text)
            || !has_latin(token.text)
            || is_intentional_mixed_script_compound(token.text)
        {
            continue;
        }
        if let Some(replacement) =
            crate::technical::canonical_technical_confusable_replacement(token.text)
        {
            let mut issue = mk_issue(
                rule,
                ctx,
                token.span,
                message.to_owned(),
                Some(replacement.clone()),
            );
            issue.proof = Some(
                crate::syntax::DiagnosticProof::new(
                    crate::syntax::DiagnosticProofKind::LexicalConflict,
                    crate::syntax::SyntaxConfidence::Strong,
                )
                .with_fact(crate::syntax::DiagnosticFact::new(
                    "mixed_technical_token",
                    token.text,
                    Some(token.span),
                ))
                .with_fact(crate::syntax::DiagnosticFact::new(
                    "canonical_technical_token",
                    replacement,
                    None,
                ))
                .with_conflict(crate::syntax::DiagnosticConflict {
                    kind: "mixed_script_technical_token".to_owned(),
                    expected: vec!["canonical Latin technical token".to_owned()],
                    observed: vec![token.text.to_owned()],
                    span: token.span,
                }),
            );
            out.push(issue);
            continue;
        }
        if ctx.analysis.span_overlaps_technical(token.span) {
            continue;
        }
        let replacement = mixed_alphabet_cyrillic_replacement(ctx, token.text);
        out.push(mk_issue(
            rule,
            ctx,
            token.span,
            message.to_owned(),
            replacement,
        ));
    }
    Ok(out)
}

fn mixed_alphabet_cyrillic_replacement(ctx: &DetectorContext<'_>, surface: &str) -> Option<String> {
    let mut fixed = String::with_capacity(surface.len());
    for ch in surface.chars() {
        let replacement = match ch {
            'a' => 'а', 'A' => 'А',
            'c' => 'с', 'C' => 'С',
            'e' => 'е', 'E' => 'Е',
            'o' => 'о', 'O' => 'О',
            'p' => 'р', 'P' => 'Р',
            'x' => 'х', 'X' => 'Х',
            'y' => 'у', 'Y' => 'У',
            'k' => 'к', 'K' => 'К',
            'm' => 'м', 'M' => 'М',
            't' => 'т', 'T' => 'Т',
            'B' => 'В', 'H' => 'Н',
            other if other.is_ascii_alphabetic() => return None,
            other => other,
        };
        fixed.push(replacement);
    }
    (!ctx.morph.analyze(&fixed).is_empty()).then_some(fixed)
}

fn confusable_tokens_detector(rule: &Rule, ctx: &DetectorContext<'_>, forms: &[String], message: &str) -> Result<Vec<Issue>> {
    token_map_detector(rule, ctx, forms, message)
}

fn phrase_map_detector(rule: &Rule, ctx: &DetectorContext<'_>, forms: &[String], message: &str) -> Result<Vec<Issue>> {
    let replacements = prepared_replacement_map(ctx, forms);
    let text_lower = ctx.analysis.lowercase_text();
    let mut out = Vec::new();
    for (bad, good) in replacements.iter() {
        if bad.is_empty() {
            continue;
        }
        let mut search_from = 0usize;
        while let Some(local) = text_lower.as_str()[search_from..].find(bad.as_str()) {
            let start = search_from + local;
            let end = start + bad.len();
            search_from = end;
            let Some(span) = text_lower.original_span(start, end) else { continue; };
            if phrase_boundary(ctx.text, span.start, span.end)
                && !ctx.analysis.is_metalinguistic_quote(span)
            {
                out.push(mk_issue(rule, ctx, span, message.to_owned(), Some(match_case(&ctx.text[span.start..span.end], good))));
            }
        }
    }
    Ok(out)
}

fn token_map_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    forms: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let replacements = prepared_replacement_map(ctx, forms);
    let mut out = Vec::new();
    for (token, key) in ctx.analysis.exact_word_keys() {
        if let Some(replacement) = replacements.get(key) {
            if ctx.analysis.span_overlaps_grammar_opaque(token.span)
                || ctx.analysis.is_metalinguistic_quote(token.span)
            {
                continue;
            }
            let fixed = match_case(token.text, replacement);
            // A curated spelling («колличество» → «количество») may
            // still help the author. It must not silently shorten a run,
            // even on a trusted rule or when the rule is selected alone.
            let review = removes_repeated_letter(key, replacement).then(|| {
                crate::syntax::DiagnosticProof::new(
                    crate::syntax::DiagnosticProofKind::LexicalConflict,
                    crate::syntax::SyntaxConfidence::Strong,
                )
                .for_editor_review(token.span, ctx.text)
                .with_conflict(crate::syntax::DiagnosticConflict {
                    kind: "curated_double_consonant".to_owned(),
                    expected: vec![fixed.clone()],
                    observed: vec![token.text.to_owned()],
                    span: token.span,
                })
            });
            let mut issue = mk_issue(rule, ctx, token.span, message.to_owned(), Some(fixed));
            issue.proof = review;
            out.push(issue);
        }
    }
    Ok(out)
}

// Compare the lowercase keys of an existing mapping. This guard never
// generates candidates and never touches the separate Н/НН grammar rules.
fn removes_repeated_letter(source: &str, target: &str) -> bool {
    if source.len() <= target.len() {
        return false;
    }
    let mut letters = source.chars();
    let mut previous = None;
    let mut rest = target;
    while let Some(letter) = letters.next() {
        let Some(tail) = rest.strip_prefix(letter) else {
            return previous == Some(letter) && is_cyrillic(letter) && letters.as_str() == rest;
        };
        previous = Some(letter);
        rest = tail;
    }
    false
}

fn zhi_shi_cha_shcha_detector(rule: &Rule, ctx: &DetectorContext<'_>, exceptions: &[String], message: &str) -> Result<Vec<Issue>> {
    let exception_set: HashSet<String> = exceptions.iter().map(|s| lower_ru(s)).collect();
    let replacements = [("жы", "жи"), ("шы", "ши"), ("чя", "ча"), ("щя", "ща"), ("чю", "чу"), ("щю", "щу")];
    let mut out = Vec::new();

    for token in ctx.word_tokens() {
        let normalized = normalize_word(token.text);
        if exception_set.contains(&normalized) {
            continue;
        }
        let mut fixed = lower_ru(token.text);
        let mut changed = false;
        for (bad, good) in replacements {
            if fixed.contains(bad) {
                fixed = fixed.replace(bad, good);
                changed = true;
            }
        }
        if changed {
            out.push(mk_issue(rule, ctx, token.span, message.to_owned(), Some(match_case(token.text, &fixed))));
        }
    }

    Ok(out)
}

fn case_sensitive_phrase_map_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    forms: &[String],
    focus_changed_word: bool,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for value in forms {
        let Some((bad, good)) = value.split_once("=>") else { continue; };
        let bad = bad.trim();
        let good = good.trim();
        if bad.is_empty() || good.is_empty() || bad == good { continue; }
        let focus = if focus_changed_word {
            Some(single_changed_word(bad, good).with_context(|| {
                format!("rule {}: focus_changed_word requires exactly one changed word: {value}", rule.id)
            })?)
        } else {
            None
        };
        let mut search_from = 0usize;
        while let Some(local) = ctx.text[search_from..].find(bad) {
            let start = search_from + local;
            let end = start + bad.len();
            if phrase_boundary(ctx.text, start, end) {
                let context_span = Span::new(start, end);
                if ctx.analysis.is_metalinguistic_quote(context_span)
                    || focus_changed_word && ctx.analysis.span_overlaps_grammar_opaque(context_span)
                {
                    search_from = end;
                    continue;
                }
                let (span, observed, replacement) = match focus {
                    Some((relative_start, relative_end, replacement)) => (
                        Span::new(start + relative_start, start + relative_end),
                        &bad[relative_start..relative_end],
                        replacement,
                    ),
                    None => (context_span, bad, good),
                };
                let mut issue = mk_issue(rule, ctx, span, message.to_owned(), Some(replacement.to_owned()));
                issue.proof = Some(
                    crate::syntax::DiagnosticProof::new(
                        if focus_changed_word {
                            crate::syntax::DiagnosticProofKind::LexicalConflict
                        } else {
                            crate::syntax::DiagnosticProofKind::TypographyConflict
                        },
                        crate::syntax::SyntaxConfidence::Strong,
                    )
                    .with_fact(crate::syntax::DiagnosticFact::new(if focus_changed_word { "observed_form" } else { "observed_name" }, observed, Some(span)))
                    .with_fact(crate::syntax::DiagnosticFact::new(if focus_changed_word { "expected_form" } else { "canonical_name" }, replacement, None))
                    .with_conflict(crate::syntax::DiagnosticConflict {
                        kind: if focus_changed_word { "contextual_word_form" } else { "noncanonical_technical_name_casing" }.to_owned(),
                        expected: vec![replacement.to_owned()],
                        observed: vec![observed.to_owned()],
                        span,
                    }),
                );
                out.push(issue);
            }
            search_from = end;
        }
    }
    Ok(out)
}

// Match the whole context, but replace only the proven changed word.
// Exact byte prefix/suffix equality prevents silently dropping other edits.
fn single_changed_word<'a>(bad: &str, good: &'a str) -> Option<(usize, usize, &'a str)> {
    let mut prefix = 0;
    for (left, right) in bad.chars().zip(good.chars()) {
        if left != right {
            break;
        }
        prefix += left.len_utf8();
    }
    let start = bad[..prefix].rfind(char::is_whitespace).map_or(0, |index| {
        index + bad[index..].chars().next().unwrap().len_utf8()
    });
    let bad_end = bad[start..].find(char::is_whitespace).map_or(bad.len(), |index| start + index);
    let good_end = good.get(start..)?.find(char::is_whitespace).map_or(good.len(), |index| start + index);
    let observed = bad.get(start..bad_end)?;
    let replacement = good.get(start..good_end)?;
    if observed.is_empty() || replacement.is_empty()
        || !observed.chars().all(char::is_alphabetic)
        || !replacement.chars().all(char::is_alphabetic)
        || bad[..start] != good[..start]
        || bad[bad_end..] != good[good_end..]
        || observed == replacement
    {
        return None;
    }
    Some((start, bad_end, replacement))
}
