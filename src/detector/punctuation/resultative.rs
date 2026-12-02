fn resultative_connector_comma_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    connectors: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let connector_set = connectors
        .iter()
        .map(|value| lower_ru(value))
        .collect::<HashSet<_>>();
    let words = ctx.word_tokens();
    let sentences = sentence_spans(ctx.text);
    let mut out = Vec::new();

    for token in words {
        if !connector_set.contains(&lower_ru(token.text))
            || ctx.analysis.span_overlaps_grammar_opaque(token.span)
            || is_inside_visible_markdown_punctuation_safe_zone(ctx.text, token.span.start)
        {
            continue;
        }
        let Some(sentence) = sentences.iter().find(|sentence| {
            sentence.start <= token.span.start && token.span.end <= sentence.end
        }) else {
            continue;
        };
        let Some(previous) = words
            .iter()
            .rev()
            .find(|word| sentence.start <= word.span.start && word.span.end <= token.span.start)
        else {
            continue;
        };
        let gap = &ctx.text[previous.span.end..token.span.start];
        if gap.is_empty() || gap.contains(['\n', '\r']) || !gap.chars().all(char::is_whitespace) {
            continue;
        }
        // A coordinating conjunction owns the clause boundary. Inserting a
        // comma between it and a resultative adverb is not justified by
        // predicates on both sides; coordination rules handle that boundary.
        if matches!(lower_ru(previous.text).as_str(), "и" | "а" | "но" | "или" | "либо" | "зато") {
            continue;
        }
        let left_has_predicate = words
            .iter()
            .rev()
            .filter(|word| sentence.start <= word.span.start && word.span.end <= token.span.start)
            .take(8)
            .any(|word| token_proves_predicate(ctx, word));
        let right_has_predicate = words
            .iter()
            .filter(|word| token.span.end <= word.span.start && word.span.end <= sentence.end)
            .take(8)
            .any(|word| token_proves_predicate(ctx, word));
        if !(left_has_predicate && right_has_predicate) {
            continue;
        }
        let candidate = Span::new(previous.span.end, token.span.start);
        let mut issue = mk_issue(rule, ctx, candidate, message.to_owned(), Some(", ".to_owned()));
        issue.proof = Some(
            crate::syntax::DiagnosticProof::new(
                crate::syntax::DiagnosticProofKind::PunctuationConflict,
                crate::syntax::SyntaxConfidence::Strong,
            )
            .with_fact(crate::syntax::DiagnosticFact::new(
                "resultative_connector", token.text, Some(token.span),
            ))
            .with_conflict(crate::syntax::DiagnosticConflict {
                kind: "missing_comma_before_resultative_connector".to_owned(),
                expected: vec!["comma before resultative connector".to_owned()],
                observed: vec!["whitespace only".to_owned()],
                span: candidate,
            }),
        );
        out.push(issue);
    }
    Ok(out)
}
