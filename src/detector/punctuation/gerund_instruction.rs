fn initial_gerund_comma_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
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
        let Some(first) = sentence_words.first() else { continue; };
        if !token_is_proven_gerund(ctx, first)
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
            "initial_gerund", first.text, Some(first.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "main_predicate", predicate.text, Some(predicate.span),
        ));
        if let Some(subject) = subject {
            proof = proof.with_fact(crate::syntax::DiagnosticFact::new(
                "main_subject", subject.text, Some(subject.span),
            ));
        }
        proof = proof.with_conflict(crate::syntax::DiagnosticConflict {
            kind: "missing_comma_after_initial_gerund_phrase".to_owned(),
            expected: vec!["comma after gerund phrase".to_owned()],
            observed: vec!["whitespace only".to_owned()],
            span: candidate,
        });
        let mut issue = mk_issue(rule, ctx, candidate, message.to_owned(), Some(", ".to_owned()));
        issue.proof = Some(proof);
        out.push(issue);
    }
    Ok(out)
}

fn proven_initial_gerund_boundary<'a>(
    ctx: &DetectorContext<'a>,
    words: &[&Token<'a>],
) -> Option<(Token<'a>, Token<'a>, Option<Token<'a>>)> {
    if let Some(predicate) = words.iter().skip(1).take(8)
        .find(|token| token_is_proven_instruction_predicate(ctx, token))
    {
        return Some(((*predicate).clone(), (*predicate).clone(), None));
    }
    let predicate = words.iter().skip(1).take(10)
        .find(|token| token_is_proven_finite_predicate(ctx, token))?;
    let subjects = words.iter().skip(1)
        .take_while(|token| token.span.start < predicate.span.start)
        .filter(|token| token_is_strict_nominative_subject(ctx, token))
        .collect::<Vec<_>>();
    if subjects.len() != 1 {
        return None;
    }
    let subject = subjects[0];
    if !subject_agrees_with_predicate(ctx, subject, predicate) {
        return None;
    }
    Some(((*subject).clone(), (*predicate).clone(), Some((*subject).clone())))
}

fn token_is_proven_gerund(ctx: &DetectorContext<'_>, token: &Token<'_>) -> bool {
    let analyses = crate::morph::prefer_project_analyses(ctx.morph.analyze(token.text));
    !analyses.is_empty() && analyses.iter().all(|analysis| analysis.pos == PartOfSpeech::Gerund)
}

fn token_is_proven_instruction_predicate(ctx: &DetectorContext<'_>, token: &Token<'_>) -> bool {
    let analyses = crate::morph::prefer_project_analyses(ctx.morph.analyze(token.text));
    !analyses.is_empty() && analyses.iter().all(|analysis| {
        analysis.pos == PartOfSpeech::Verb
            && analysis.features.verb_form == Some(crate::morph::VerbForm::Finite)
            && analysis.features.mood == Some(crate::morph::Mood::Imperative)
            && analysis.features.person == Some(crate::morph::Person::Second)
    })
}

fn token_is_proven_finite_predicate(ctx: &DetectorContext<'_>, token: &Token<'_>) -> bool {
    let analyses = crate::morph::prefer_project_analyses(ctx.morph.analyze(token.text));
    !analyses.is_empty() && analyses.iter().all(|analysis| {
        analysis.pos == PartOfSpeech::Verb
            && analysis.features.verb_form == Some(crate::morph::VerbForm::Finite)
            && analysis.features.mood != Some(crate::morph::Mood::Imperative)
    })
}

fn token_is_strict_nominative_subject(ctx: &DetectorContext<'_>, token: &Token<'_>) -> bool {
    let analyses = crate::morph::prefer_project_analyses(ctx.morph.analyze(token.text));
    let nominal = analyses.iter().filter(|analysis| {
        matches!(analysis.pos, PartOfSpeech::Noun | PartOfSpeech::Pronoun)
    }).collect::<Vec<_>>();
    !nominal.is_empty() && nominal.iter().all(|analysis| {
        analysis.features.case == Some(crate::morph::Case::Nominative)
    })
}

fn subject_agrees_with_predicate(
    ctx: &DetectorContext<'_>,
    subject: &Token<'_>,
    predicate: &Token<'_>,
) -> bool {
    let subjects = ctx.morph.analyze(subject.text);
    let predicates = ctx.morph.analyze(predicate.text);
    subjects.iter().any(|subject| predicates.iter().any(|predicate| {
        crate::morph::subject_predicate_agreement_check(subject, predicate).compatibility
            == crate::morph::MorphCompatibility::Compatible
    }))
}
