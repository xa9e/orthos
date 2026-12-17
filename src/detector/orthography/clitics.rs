fn clitic_hyphen_missing_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    group: &str,
    message: &str,
) -> Result<Vec<Issue>> {
    let Some(group) = CliticHyphenGroup::parse(group) else {
        anyhow::bail!(
            "unknown clitic hyphen group `{}` in rule `{}`",
            group,
            rule.id
        );
    };
    let mut out = Vec::new();

    for (start, window) in ctx.tokens().windows(3).enumerate() {
        let [base, ws, particle] = window else {
            continue;
        };
        if base.kind != TokenKind::Word
            || ws.kind != TokenKind::Whitespace
            || ws.text.contains(['\n', '\r'])
            || particle.kind != TokenKind::Word
        {
            continue;
        }
        let Some(suggestion) =
            RussianCliticModel::suggest_missing_hyphen(base.text, particle.text, group)
        else {
            continue;
        };
        if group == CliticHyphenGroup::EmphaticToPronounSeed
            && (emphatic_to_has_demonstrative_complement(ctx, start + 2, base.text)
                || emphatic_to_has_alternating_or_idiomatic_reading(ctx, start + 2))
        {
            continue;
        }
        out.push(mk_issue(
            rule,
            ctx,
            Span::new(base.span.start, particle.span.end),
            message.to_owned(),
            Some(suggestion.replacement),
        ));
    }

    Ok(out)
}

// Adjacent non-whitespace token across at most one logical line break.
fn clitic_next_local_token(ctx: &DetectorContext<'_>, index: usize) -> Option<usize> {
    let tokens = ctx.tokens();
    let next = crate::syntax::next_non_space_token(tokens, index)?;
    let mut line_breaks = 0;
    let mut previous_cr = false;
    for ch in ctx.text[tokens[index].span.end..tokens[next].span.start].chars() {
        if ch == '\r' || (ch == '\n' && !previous_cr) {
            line_breaks += 1;
            if line_breaks >= 2 {
                return None;
            }
        }
        previous_cr = ch == '\r';
    }
    Some(next)
}

fn emphatic_to_has_demonstrative_complement(
    ctx: &DetectorContext<'_>,
    particle_index: usize,
    base: &str,
) -> bool {
    use crate::morph::{Case, Gender, Number};

    // The lexical seed has already established the ambiguous surface "то".
    // Do not require the optional morphology backend to contain that word.
    let tokens = ctx.tokens();
    let next_local = |index| clitic_next_local_token(ctx, index);
    let Some(mut complement_index) = next_local(particle_index) else {
        return false;
    };
    let has_comma = tokens[complement_index].kind == TokenKind::Punctuation
        && tokens[complement_index].text == ",";
    if has_comma {
        let Some(next) = next_local(complement_index) else {
            return false;
        };
        complement_index = next;
    }
    let complement = &tokens[complement_index];
    if complement.kind != TokenKind::Word {
        return false;
    }
    let word = lower_ru(complement.text);
    let readings = crate::morph::prefer_project_analyses(ctx.morph.analyze(complement.text));

    if !has_comma
        && (matches!(word.as_str(), "же" | "самое")
            || readings.iter().any(|analysis| {
                matches!(analysis.pos, PartOfSpeech::Noun | PartOfSpeech::Adjective)
                    && analysis.features.gender == Some(Gender::Neuter)
                    && analysis.features.number == Some(Number::Singular)
                    && matches!(
                        analysis.features.case,
                        Some(Case::Nominative | Case::Accusative)
                    )
            }))
    {
        return true;
    }

    // Without a comma, personal-pronoun questions such as "Он то что
    // сказал?" do not prove a relative clause. "Это то что..." is a
    // frequent demonstrative construction with a missing comma.
    if !has_comma && lower_ru(base) != "это" {
        return false;
    }
    // Closed-class forms also work with the intentionally sparse demo
    // lexicon. Morphology remains useful for other licensed readings.
    let is_relative = |word: &str| {
        matches!(
            lower_ru(word).as_str(),
            "что"
                | "чего"
                | "чему"
                | "чем"
                | "чём"
                | "кто"
                | "кого"
                | "кому"
                | "кем"
                | "ком"
                | "какой"
                | "какая"
                | "какое"
                | "какие"
                | "какого"
                | "какому"
                | "каким"
                | "каком"
                | "какую"
                | "какою"
                | "каких"
                | "какими"
                | "который"
                | "которая"
                | "которое"
                | "которые"
                | "которого"
                | "которому"
                | "которым"
                | "котором"
                | "которой"
                | "которую"
                | "которою"
                | "которых"
                | "которыми"
                | "чей"
                | "чья"
                | "чьё"
                | "чье"
                | "чьи"
                | "чьего"
                | "чьему"
                | "чьим"
                | "чьём"
                | "чьем"
                | "чьей"
                | "чью"
                | "чьею"
                | "чьих"
                | "чьими"
        ) || crate::morph::prefer_project_analyses(ctx.morph.analyze(word))
            .iter()
            .any(|analysis| {
                matches!(
                    analysis.pos,
                    PartOfSpeech::Pronoun | PartOfSpeech::Adjective
                ) && analysis.features.case.is_some()
                    && matches!(
                        lower_ru(&analysis.lemma).as_str(),
                        "что" | "кто" | "который" | "какой" | "чей"
                    )
            })
    };
    if is_relative(complement.text) {
        return true;
    }
    if matches!(
        word.as_str(),
        "где" | "куда" | "откуда" | "когда" | "почему" | "зачем" | "как"
    ) {
        // "Это-то как раз..." and "Это-то как будто..." are not
        // demonstrative-relative constructions.
        return word != "как"
            || !next_local(complement_index).is_some_and(|next| {
                matches!(lower_ru(tokens[next].text).as_str(), "раз" | "будто" | "бы")
            });
    }
    crate::morph::is_known_russian_preposition(complement.text)
        && next_local(complement_index).is_some_and(|next| {
            tokens[next].kind == TokenKind::Word && is_relative(tokens[next].text)
        })
}

// These closed-class cues are reasons to abstain from inserting a
// hyphen, not proof that the entire coordination is grammatical.
fn emphatic_to_has_alternating_or_idiomatic_reading(
    ctx: &DetectorContext<'_>,
    particle_index: usize,
) -> bool {
    let tokens = ctx.tokens();
    let next = |index| clitic_next_local_token(ctx, index);
    let word_is = |index: usize, value: &str| {
        tokens[index].kind == TokenKind::Word && lower_ru(tokens[index].text) == value
    };
    let Some(first) = next(particle_index) else {
        return false;
    };
    if word_is(first, "и") && next(first).is_some_and(|i| word_is(i, "дело")) {
        return true;
    }
    let paired_li = word_is(first, "ли");
    let Some(first_member) = (if paired_li { next(first) } else { Some(first) }) else {
        return false;
    };
    if !matches!(
        tokens[first_member].kind,
        TokenKind::Word | TokenKind::Number
    ) {
        return false;
    }

    // Bound lookahead and stop at every non-comma punctuation token,
    // paragraph boundary, or opaque span. Do not scan unrelated sentences.
    let mut cursor = first_member;
    for _ in 0..48 {
        let Some(i) = next(cursor) else {
            return false;
        };
        let token = &tokens[i];
        if ctx.analysis.span_overlaps_grammar_opaque(token.span) {
            return false;
        }
        if token.kind == TokenKind::Punctuation {
            if token.text != "," {
                return false;
            }
            let Some(marker) = next(i) else {
                return false;
            };
            if !word_is(marker, "то") {
                return false;
            }
            let Some(after) = next(marker) else {
                return false;
            };
            if paired_li != word_is(after, "ли") {
                return false;
            }
            let Some(member) = (if paired_li { next(after) } else { Some(after) }) else {
                return false;
            };
            // Exclude explanatory "то есть" and common demonstratives,
            // which do not supply evidence for an alternating conjunction.
            return matches!(tokens[member].kind, TokenKind::Word | TokenKind::Number)
                && !matches!(
                    lower_ru(tokens[member].text).as_str(),
                    "есть" | "же" | "самое" | "что"
                )
                && !ctx
                    .analysis
                    .span_overlaps_grammar_opaque(tokens[member].span);
        }
        if !matches!(token.kind, TokenKind::Word | TokenKind::Number) {
            return false;
        }
        cursor = i;
    }
    false
}

fn negated_verb_spacing_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();

    for token in ctx.word_tokens() {
        let Some(suggestion) = split_negated_verb_candidate(token.text, ctx.morph) else {
            continue;
        };
        // Match lexical token maps: discussing an error is not making it.
        if ctx.analysis.is_metalinguistic_quote(token.span) {
            continue;
        }
        out.push(mk_issue(
            rule,
            ctx,
            token.span,
            message.to_owned(),
            Some(suggestion.replacement),
        ));
    }

    Ok(out)
}

fn taki_particle_hyphen_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for window in ctx.tokens().windows(3) {
        let [base, ws, particle] = window else {
            continue;
        };
        if base.kind != TokenKind::Word
            || ws.kind != TokenKind::Whitespace
            || ws.text.contains(['\n', '\r'])
            || particle.kind != TokenKind::Word
            || ctx
                .analysis
                .span_overlaps_technical(Span::new(base.span.start, particle.span.end))
        {
            continue;
        }
        let Some(replacement) =
            RussianCliticModel::suggest_taki_hyphen(base.text, particle.text, ctx.morph)
        else {
            continue;
        };
        out.push(mk_issue(
            rule,
            ctx,
            Span::new(base.span.start, particle.span.end),
            message.to_owned(),
            Some(replacement),
        ));
    }
    Ok(out)
}

fn imperative_ka_hyphen_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for window in ctx.tokens().windows(3) {
        let [base, ws, particle] = window else {
            continue;
        };
        if base.kind != TokenKind::Word
            || ws.kind != TokenKind::Whitespace
            || ws.text.contains(['\n', '\r'])
            || particle.kind != TokenKind::Word
        {
            continue;
        }
        let Some(replacement) =
            RussianCliticModel::suggest_imperative_ka_hyphen(base.text, particle.text, ctx.morph)
        else {
            continue;
        };
        out.push(mk_issue(
            rule,
            ctx,
            Span::new(base.span.start, particle.span.end),
            message.to_owned(),
            Some(replacement),
        ));
    }
    Ok(out)
}

fn postpositive_de_hyphen_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let tokens = ctx.tokens();
    let mut out = Vec::new();
    for (start, window) in tokens.windows(3).enumerate() {
        let [base, ws, particle] = window else {
            continue;
        };
        let span = Span::new(base.span.start, particle.span.end);
        if base.kind != TokenKind::Word
            || ws.kind != TokenKind::Whitespace
            || ws.text.contains(['\n', '\r'])
            || particle.kind != TokenKind::Word
            || ctx.analysis.span_overlaps_technical(span)
            || postpositive_de_has_proper_name_continuation(ctx, start + 2)
        {
            continue;
        }
        let Some(replacement) =
            RussianCliticModel::suggest_postpositive_de_hyphen(base.text, particle.text, ctx.morph)
        else {
            continue;
        };
        let mut issue = mk_issue(rule, ctx, span, message.to_owned(), Some(replacement));
        issue.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::LexicalConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_fact(crate::syntax::DiagnosticFact::new(
                "postpositive_particle",
                "де",
                Some(particle.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "host_token",
                base.text,
                Some(base.span),
            ))
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "PostpositiveDeSeparatedFromHost".to_owned(),
                expected: vec!["HyphenatedParticle".to_owned()],
                observed: vec!["SeparateParticle".to_owned()],
                span,
            }),
        );
        out.push(issue);
    }
    Ok(out)
}

fn postpositive_de_has_proper_name_continuation(
    ctx: &DetectorContext<'_>,
    particle_index: usize,
) -> bool {
    let Some(next) = ctx
        .tokens()
        .iter()
        .skip(particle_index + 1)
        .find(|token| token.kind != TokenKind::Whitespace)
    else {
        return false;
    };
    if next.kind != TokenKind::Word {
        return false;
    }
    let uppercase = next.text.chars().next().is_some_and(char::is_uppercase);
    if uppercase {
        return true;
    }
    crate::morph::prefer_project_analyses(ctx.morph.analyze(next.text))
        .iter()
        .any(|analysis| {
            analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::ProperName)
        })
}
