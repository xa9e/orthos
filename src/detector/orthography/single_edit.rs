const SINGLE_SUBSTITUTION_VOWELS: &[char] = &['а', 'е', 'ё', 'и', 'о', 'у', 'ы', 'э', 'ю', 'я'];

fn cyrillic_single_substitution_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    // With full morphology the wider search owns both the proposal and the
    // KEEP decision. This narrower legacy heuristic must not turn an ambiguous
    // or review-only result into a bulk fix in Default/Strict. It remains
    // available when explicitly selected on its own for comparison.
    if ctx.analysis.productive_spelling.is_some() {
        return Ok(Vec::new());
    }
    let sentence_initial_words = single_substitution_sentence_initial_word_starts(ctx);
    let mut candidate_cache = HashMap::<String, BTreeSet<String>>::new();
    let mut out = Vec::new();

    for token in ctx.word_tokens() {
        if ctx.analysis.span_overlaps_grammar_opaque(token.span)
            || ctx.analysis.span_overlaps_technical(token.span)
            || span_touches_identifier_underscore(ctx.text, token.span)
            || !eligible_cyrillic_spelling_token(token.text)
            || !single_substitution_surface_is_safe(token.text)
            || !single_substitution_case_is_safe(
                token.text,
                token.span.start,
                &sentence_initial_words,
            )
            || !ctx.analysis.raw_surface_readings(token.text).is_empty()
        {
            continue;
        }

        let source = lower_ru(token.text);
        let candidates = candidate_cache
            .entry(source.clone())
            .or_insert_with(|| known_safe_single_substitution_candidates(ctx, &source));
        if candidates.is_empty() {
            continue;
        }

        let rendered_candidates = candidates
            .iter()
            .map(|candidate| preserve_cyrillic_case(token.text, candidate))
            .collect::<Vec<_>>();
        let replacement = (rendered_candidates.len() == 1)
            .then(|| rendered_candidates[0].clone());
        let issue_message = if replacement.is_some() {
            message.to_owned()
        } else {
            format!(
                "{message} Найдено несколько словарных вариантов; автоматическое исправление не предлагается."
            )
        };

        let mut issue = mk_issue(
            rule,
            ctx,
            token.span,
            issue_message,
            replacement.clone(),
        );
        issue.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::LexicalConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_fact(crate::syntax::DiagnosticFact::new(
                "unknown_cyrillic_word",
                token.text,
                Some(token.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                if replacement.is_some() {
                    "unique_safe_single_substitution_candidate"
                } else {
                    "ambiguous_safe_single_substitution_candidates"
                },
                rendered_candidates.join(" | "),
                None,
            ))
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: if replacement.is_some() {
                    "unknown_word_with_unique_safe_single_substitution".to_owned()
                } else {
                    "unknown_word_with_ambiguous_safe_single_substitutions".to_owned()
                },
                expected: rendered_candidates,
                observed: vec![token.text.to_owned()],
                span: token.span,
            }),
        );
        out.push(issue);
    }

    Ok(out)
}

fn single_substitution_sentence_initial_word_starts(
    ctx: &DetectorContext<'_>,
) -> HashSet<usize> {
    let words = ctx.word_tokens();
    ctx.analysis.sentences().iter().copied()
        .filter_map(|sentence| {
            words
                .iter()
                .find(|token| {
                    token.span.start >= sentence.start && token.span.end <= sentence.end
                })
                .map(|token| token.span.start)
        })
        .collect()
}

fn single_substitution_surface_is_safe(surface: &str) -> bool {
    let lower = lower_ru(surface);
    // Reflexive verb spellings have productive -ся/-сь morphology and are covered by
    // dedicated verbal/tsya rules. A compact lexicon can otherwise confuse aspect or
    // conjugation neighbours such as завершаться -> завершиться.
    !lower.ends_with("ся") && !lower.ends_with("сь")
}

fn single_substitution_case_is_safe(
    surface: &str,
    token_start: usize,
    sentence_initial_words: &HashSet<usize>,
) -> bool {
    let chars = surface.chars().collect::<Vec<_>>();
    if chars.iter().all(|ch| !ch.is_uppercase()) {
        return true;
    }
    chars.first().is_some_and(|ch| ch.is_uppercase())
        && chars.iter().skip(1).all(|ch| !ch.is_uppercase())
        && sentence_initial_words.contains(&token_start)
}

fn known_safe_single_substitution_candidates(
    ctx: &DetectorContext<'_>,
    source: &str,
) -> BTreeSet<String> {
    let mut chars = source.chars().collect::<Vec<_>>();
    let mut candidates = BTreeSet::new();

    for index in 0..chars.len() {
        let original = chars[index];
        if SINGLE_SUBSTITUTION_VOWELS.contains(&original)
            && single_substitution_vowel_position_is_safe(index, chars.len())
        {
            for replacement in SINGLE_SUBSTITUTION_VOWELS.iter().copied() {
                if replacement == original {
                    continue;
                }
                chars[index] = replacement;
                collect_known_single_substitution_surface(ctx, source, &chars, &mut candidates);
            }
        }
        if let Some(replacement) = paired_voicing_consonant(original) {
            chars[index] = replacement;
            collect_known_single_substitution_surface(ctx, source, &chars, &mut candidates);
        }
        chars[index] = original;
    }

    candidates
}

fn collect_known_single_substitution_surface(
    ctx: &DetectorContext<'_>,
    source: &str,
    chars: &[char],
    candidates: &mut BTreeSet<String>,
) {
    let candidate = chars.iter().collect::<String>();
    for analysis in ctx.morph.analyze(&candidate) {
        let canonical = lower_ru(&analysis.form);
        let lemma = lower_ru(&analysis.lemma);
        if canonical == lemma
            && eligible_cyrillic_spelling_token(&canonical)
            && safe_single_substitution(source, &canonical)
        {
            candidates.insert(canonical);
        }
    }
}

fn safe_single_substitution(source: &str, candidate: &str) -> bool {
    let source = source.chars().collect::<Vec<_>>();
    let candidate = candidate.chars().collect::<Vec<_>>();
    if source.len() != candidate.len() {
        return false;
    }
    let mut difference = None;
    for (index, (left, right)) in source
        .iter()
        .copied()
        .zip(candidate.iter().copied())
        .enumerate()
    {
        if left == right {
            continue;
        }
        if difference.is_some() {
            return false;
        }
        difference = Some((index, left, right));
    }
    difference.is_some_and(|(index, left, right)| {
        (SINGLE_SUBSTITUTION_VOWELS.contains(&left)
            && SINGLE_SUBSTITUTION_VOWELS.contains(&right)
            && single_substitution_vowel_position_is_safe(index, source.len()))
            || paired_voicing_consonant(left) == Some(right)
    })
}

fn single_substitution_vowel_position_is_safe(index: usize, len: usize) -> bool {
    // The active morphology can be intentionally compact and omit ordinary inflected
    // forms. Avoid treating an unknown ending as a typo merely because another
    // dictionary headword is one vowel away (синей -> синий, команды -> команда).
    // Root-oriented vowel mistakes remain in scope; consonant-pair substitutions are
    // not subject to this suffix guard.
    index.saturating_add(3) < len
}

fn paired_voicing_consonant(ch: char) -> Option<char> {
    Some(match ch {
        'б' => 'п',
        'п' => 'б',
        'в' => 'ф',
        'ф' => 'в',
        'г' => 'к',
        'к' => 'г',
        'д' => 'т',
        'т' => 'д',
        'ж' => 'ш',
        'ш' => 'ж',
        'з' => 'с',
        'с' => 'з',
        _ => return None,
    })
}
