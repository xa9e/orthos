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

fn is_metalinguistic_quoted_match(text: &str, span: Span) -> bool {
    let Some(quoted) = crate::syntax::direct_speech_spans(text)
        .into_iter()
        .find(|quoted| quoted.inner_span.start <= span.start && span.end <= quoted.inner_span.end)
    else {
        return false;
    };

    let context_start = sentence_spans(text)
        .into_iter()
        .find(|sentence| sentence.start <= quoted.quote_span.start && quoted.quote_span.start < sentence.end)
        .map_or(0, |sentence| sentence.start);
    let prefix = lower_ru(&text[context_start..quoted.quote_span.start]);

    let source_context = ["словар", "учебник", "стать", "лингвист"]
        .iter()
        .any(|cue| prefix.contains(cue));
    let mentioned_form = ["форма", "форму", "формы", "формой", "форме", "выражени", "слово", "словосочетан", "пример", "вариант"]
        .iter()
        .any(|cue| prefix.contains(cue));
    let normative_evaluation = ["ошиб", "ненорматив", "простореч", "разговорн", "неправильн", "правописан", "орфограф"]
        .iter()
        .any(|cue| prefix.contains(cue));

    usize::from(source_context) + usize::from(mentioned_form) + usize::from(normative_evaluation) >= 2
}

fn phrase_map_detector(rule: &Rule, ctx: &DetectorContext<'_>, forms: &[String], message: &str) -> Result<Vec<Issue>> {
    let replacements = parse_replacement_map(forms);
    let text_lower = lower_ru(ctx.text);
    let mut out = Vec::new();
    for (bad, good) in replacements {
        let mut search_from = 0usize;
        while let Some(local) = text_lower[search_from..].find(&bad) {
            let start = search_from + local;
            let end = start + bad.len();
            if phrase_boundary(ctx.text, start, end) {
                let span = Span::new(start, end);
                if !is_metalinguistic_quoted_match(ctx.text, span) {
                    out.push(mk_issue(rule, ctx, span, message.to_owned(), Some(good.clone())));
                }
            }
            search_from = end;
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
    let replacements = parse_replacement_map(forms);
    let mut out = Vec::new();
    for token in ctx.word_tokens() {
        let normalized = normalize_word(token.text);
        if let Some(replacement) = replacements.get(&normalized) {
            if is_metalinguistic_quoted_match(ctx.text, token.span) {
                continue;
            }
            let fixed = match_case(token.text, replacement);
            out.push(mk_issue(rule, ctx, token.span, message.to_owned(), Some(fixed)));
        }
    }
    Ok(out)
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

fn tsya_heuristic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    infinitive_triggers: &[String],
    finite_subjects: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let infinitive_triggers: HashSet<String> = infinitive_triggers.iter().map(|s| lower_ru(s)).collect();
    let finite_subjects: HashSet<String> = finite_subjects.iter().map(|s| lower_ru(s)).collect();
    let words = ctx.word_tokens();
    let mut out = Vec::new();

    for pair in words.windows(2) {
        if ctx.text[pair[0].span.end..pair[1].span.start].contains(['\n', '\r']) {
            continue;
        }
        let prev = normalize_word(pair[0].text);
        let current = normalize_word(pair[1].text);
        if infinitive_triggers.contains(&prev) && current.ends_with("тся") {
            let fixed = replace_suffix(pair[1].text, "тся", "ться");
            if tsya_candidate_is_infinitive(&fixed, ctx.morph) {
                out.push(mk_issue(rule, ctx, pair[1].span, message.to_owned(), Some(fixed)));
            }
        } else if finite_subjects.contains(&prev) && current.ends_with("ться") {
            let fixed = replace_suffix(pair[1].text, "ться", "тся");
            if tsya_candidate_matches_subject(&prev, &fixed, ctx.morph) {
                out.push(mk_issue(rule, ctx, pair[1].span, message.to_owned(), Some(fixed)));
            }
        }
    }

    Ok(out)
}

fn tsya_candidate_is_infinitive(candidate: &str, morph: &dyn MorphAnalyzer) -> bool {
    crate::morph::prefer_project_analyses(morph.analyze(candidate))
        .iter()
        .any(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Verb
                && analysis.features.verb_form == Some(crate::morph::VerbForm::Infinitive)
        })
}

fn tsya_candidate_matches_subject(
    subject: &str,
    candidate: &str,
    morph: &dyn MorphAnalyzer,
) -> bool {
    let expected = match subject {
        "я" => (crate::morph::Person::First, crate::morph::Number::Singular),
        "ты" => (crate::morph::Person::Second, crate::morph::Number::Singular),
        "он" | "она" | "оно" | "кто" | "что" => {
            (crate::morph::Person::Third, crate::morph::Number::Singular)
        }
        "мы" => (crate::morph::Person::First, crate::morph::Number::Plural),
        "вы" => (crate::morph::Person::Second, crate::morph::Number::Plural),
        "они" => (crate::morph::Person::Third, crate::morph::Number::Plural),
        _ => return false,
    };
    crate::morph::prefer_project_analyses(morph.analyze(candidate))
        .iter()
        .any(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Verb
                && analysis.features.person == Some(expected.0)
                && analysis.features.number == Some(expected.1)
        })
}

fn case_sensitive_phrase_map_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    forms: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for value in forms {
        let Some((bad, good)) = value.split_once("=>") else { continue; };
        let bad = bad.trim();
        let good = good.trim();
        if bad.is_empty() || good.is_empty() || bad == good { continue; }
        let mut search_from = 0usize;
        while let Some(local) = ctx.text[search_from..].find(bad) {
            let start = search_from + local;
            let end = start + bad.len();
            if phrase_boundary(ctx.text, start, end) {
                let span = Span::new(start, end);
                if is_metalinguistic_quoted_match(ctx.text, span) {
                    search_from = end;
                    continue;
                }
                let mut issue = mk_issue(rule, ctx, span, message.to_owned(), Some(good.to_owned()));
                issue.proof = Some(
                    crate::syntax::DiagnosticProof::new(
                        crate::syntax::DiagnosticProofKind::TypographyConflict,
                        crate::syntax::SyntaxConfidence::Strong,
                    )
                    .with_fact(crate::syntax::DiagnosticFact::new("observed_name", bad, Some(span)))
                    .with_fact(crate::syntax::DiagnosticFact::new("canonical_name", good, None))
                    .with_conflict(crate::syntax::DiagnosticConflict {
                        kind: "noncanonical_technical_name_casing".to_owned(),
                        expected: vec![good.to_owned()],
                        observed: vec![bad.to_owned()],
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
