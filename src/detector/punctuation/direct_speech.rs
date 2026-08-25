fn direct_speech_colon_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    speech_verbs: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let speech_verbs = speech_verbs
        .iter()
        .map(|lemma| lower_ru(lemma))
        .collect::<HashSet<_>>();
    let mut out = Vec::new();
    for direct in crate::syntax::direct_speech_spans(ctx.text) {
        if direct.opening_quote != '«'
            || direct.closing_quote != '»'
            || !direct_speech_inner_is_strong(ctx, direct.inner_span)
        {
            continue;
        }
        let Some(sentence) = sentence_spans(ctx.text).into_iter().find(|sentence| {
            sentence.start <= direct.quote_span.start && direct.quote_span.end <= sentence.end
        }) else {
            continue;
        };
        let words = ctx
            .word_tokens()
            .iter()
            .filter(|token| {
                sentence.start <= token.span.start && token.span.end <= direct.quote_span.start
            })
            .collect::<Vec<_>>();
        if words.len() != 2 {
            continue;
        }
        let subject = words[0];
        let verb = words[1];
        if !token_is_strict_nominative_subject(ctx, subject)
            || !direct_speech_verb_is_proven(ctx, verb, &speech_verbs)
            || !subject_agrees_with_predicate(ctx, subject, verb)
        {
            continue;
        }
        let gap = &ctx.text[verb.span.end..direct.quote_span.start];
        if gap.is_empty()
            || gap.contains(['\n', '\r'])
            || !gap.chars().all(char::is_whitespace)
        {
            continue;
        }
        let candidate = Span::new(verb.span.end, direct.quote_span.start);
        let covered = Span::new(subject.span.start, direct.quote_span.end);
        if ctx.analysis.span_overlaps_technical(covered) {
            continue;
        }
        let mut issue = mk_issue(
            rule,
            ctx,
            candidate,
            message.to_owned(),
            Some(": ".to_owned()),
        );
        issue.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::PunctuationConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_fact(crate::syntax::DiagnosticFact::new(
                "author_subject",
                subject.text,
                Some(subject.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "speech_verb",
                verb.text,
                Some(verb.span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "direct_speech",
                &ctx.text[direct.inner_span.start..direct.inner_span.end],
                Some(direct.quote_span),
            ))
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "missing_colon_before_direct_speech".to_owned(),
                expected: vec!["colon before direct speech".to_owned()],
                observed: vec!["whitespace only".to_owned()],
                span: candidate,
            }),
        );
        out.push(issue);
    }
    Ok(out)
}

fn direct_speech_inner_is_strong(ctx: &DetectorContext<'_>, inner: Span) -> bool {
    if ctx.text[inner.start..inner.end]
        .trim_end()
        .chars()
        .next_back()
        .is_some_and(|ch| matches!(ch, '?' | '!'))
    {
        return true;
    }
    let words = ctx
        .word_tokens()
        .iter()
        .filter(|token| inner.start <= token.span.start && token.span.end <= inner.end)
        .collect::<Vec<_>>();
    if !(2..=6).contains(&words.len()) {
        return false;
    }
    let subjects = words
        .iter()
        .filter(|token| token_is_strict_nominative_subject(ctx, token))
        .collect::<Vec<_>>();
    let predicates = words
        .iter()
        .filter(|token| token_is_proven_nonimperative_predicate(ctx, token))
        .collect::<Vec<_>>();
    subjects.len() == 1
        && predicates.len() == 1
        && subjects[0].span.start < predicates[0].span.start
        && subject_agrees_with_predicate(ctx, subjects[0], predicates[0])
}

fn direct_speech_verb_is_proven(
    ctx: &DetectorContext<'_>,
    token: &Token<'_>,
    speech_verbs: &HashSet<String>,
) -> bool {
    let analyses = crate::morph::prefer_project_analyses(ctx.morph.analyze(token.text));
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            analysis.pos == PartOfSpeech::Verb
                && speech_verbs.contains(&lower_ru(&analysis.lemma))
                && analysis.supports_subject_predicate_agreement()
                && analysis.features.mood != Some(crate::morph::Mood::Imperative)
        })
}
