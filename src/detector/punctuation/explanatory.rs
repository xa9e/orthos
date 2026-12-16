fn explanatory_connector_comma_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    phrases: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let phrase_words = phrases
        .iter()
        .filter_map(|phrase| {
            let words = phrase
                .split_whitespace()
                .map(lower_ru)
                .collect::<Vec<_>>();
            (words.len() == 2).then_some(words)
        })
        .collect::<Vec<_>>();
    if phrase_words.is_empty() {
        return Ok(Vec::new());
    }

    let words = ctx.word_tokens();
    let sentences = ctx.analysis.sentences();
    let mut out = Vec::new();

    for pair in words.windows(2) {
        let [first, second] = pair else { continue; };
        if !phrase_words.iter().any(|phrase| {
            phrase[0] == lower_ru(first.text) && phrase[1] == lower_ru(second.text)
        }) {
            continue;
        }
        let between_phrase = &ctx.text[first.span.end..second.span.start];
        if between_phrase.contains(['\n', '\r'])
            || between_phrase.is_empty()
            || !between_phrase.chars().all(char::is_whitespace)
            || ctx.analysis.span_overlaps_grammar_opaque(Span::new(first.span.start, second.span.end))
            || is_inside_visible_markdown_punctuation_safe_zone(ctx.text, first.span.start)
        {
            continue;
        }
        let Some(sentence) = sentences.iter().find(|sentence| {
            sentence.start <= first.span.start && second.span.end <= sentence.end
        }) else {
            continue;
        };
        let Some(previous) = words
            .iter()
            .rev()
            .find(|word| sentence.start <= word.span.start && word.span.end <= first.span.start)
        else {
            continue;
        };
        let gap = &ctx.text[previous.span.end..first.span.start];
        if gap.is_empty() || gap.contains(['\n', '\r']) || !gap.chars().all(char::is_whitespace) {
            continue;
        }

        let left_has_predicate = words
            .iter()
            .rev()
            .filter(|word| sentence.start <= word.span.start && word.span.end <= first.span.start)
            .take(8)
            .any(|word| explanatory_token_proves_predicate(ctx, word));
        let right_has_predicate = words
            .iter()
            .filter(|word| second.span.end <= word.span.start && word.span.end <= sentence.end)
            .take(8)
            .any(|word| explanatory_token_proves_predicate(ctx, word));
        if !(left_has_predicate && right_has_predicate) {
            continue;
        }

        let candidate = Span::new(previous.span.end, first.span.start);
        let phrase_surface = &ctx.text[first.span.start..second.span.end];
        let mut issue = mk_issue(rule, ctx, candidate, message.to_owned(), Some(", ".to_owned()));
        issue.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::PunctuationConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_fact(crate::syntax::DiagnosticFact::new(
                "explanatory_connector",
                phrase_surface,
                Some(Span::new(first.span.start, second.span.end)),
            ))
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "missing_comma_before_explanatory_connector".to_owned(),
                expected: vec!["comma before explanatory connector".to_owned()],
                observed: vec!["whitespace only".to_owned()],
                span: candidate,
            }),
        );
        out.push(issue);
    }
    Ok(out)
}

fn explanatory_token_proves_predicate(ctx: &DetectorContext<'_>, token: &Token<'_>) -> bool {
    let analyses = ctx.analysis.raw_surface_readings(token.text).into_owned();
    !analyses.is_empty()
        && analyses
            .iter()
            .all(crate::morph::MorphAnalysis::supports_subject_predicate_agreement)
}
