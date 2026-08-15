fn kak_tak_i_comma_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let words = ctx.word_tokens();
    let sentences = sentence_spans(ctx.text);
    let mut out = Vec::new();

    for (index, first) in words.iter().enumerate() {
        if lower_ru(first.text) != "как" || ctx.analysis.span_overlaps_grammar_opaque(first.span) {
            continue;
        }
        let Some(sentence) = sentences.iter().find(|sentence| {
            sentence.start <= first.span.start && first.span.end <= sentence.end
        }) else {
            continue;
        };

        let upper = (index + 10).min(words.len());
        for second_index in index + 2..upper {
            let second = &words[second_index];
            if second.span.end > sentence.end {
                break;
            }
            if lower_ru(second.text) != "так" {
                continue;
            }
            let Some(and_word) = words.get(second_index + 1) else {
                continue;
            };
            if and_word.span.end > sentence.end || lower_ru(and_word.text) != "и" {
                continue;
            }
            let between_second_and_i = &ctx.text[second.span.end..and_word.span.start];
            if between_second_and_i.is_empty()
                || between_second_and_i.contains(['\n', '\r'])
                || !between_second_and_i.chars().all(char::is_whitespace)
            {
                continue;
            }
            let Some(after_i) = words.get(second_index + 2) else {
                continue;
            };
            if after_i.span.end > sentence.end {
                continue;
            }
            let previous = &words[second_index - 1];
            if previous.span.start <= first.span.end {
                continue;
            }
            let gap = &ctx.text[previous.span.end..second.span.start];
            if gap.is_empty() || gap.contains(['\n', '\r']) || !gap.chars().all(char::is_whitespace) {
                continue;
            }
            let covered = Span::new(first.span.start, after_i.span.end);
            if ctx.analysis.span_overlaps_grammar_opaque(covered) {
                continue;
            }
            let candidate = Span::new(previous.span.end, second.span.start);
            let mut issue = mk_issue(
                rule,
                ctx,
                candidate,
                message.to_owned(),
                Some(", ".to_owned()),
            );
            issue.proof = Some(
                crate::syntax::DiagnosticProof::new(
                    crate::syntax::DiagnosticProofKind::PunctuationConflict,
                    crate::syntax::SyntaxConfidence::Strong,
                )
                .with_fact(crate::syntax::DiagnosticFact::new(
                    "paired_conjunction_first",
                    first.text,
                    Some(first.span),
                ))
                .with_fact(crate::syntax::DiagnosticFact::new(
                    "paired_conjunction_second",
                    "так и",
                    Some(Span::new(second.span.start, and_word.span.end)),
                ))
                .with_conflict(crate::syntax::DiagnosticConflict {
                    kind: "missing_comma_in_kak_tak_i_pair".to_owned(),
                    expected: vec!["comma before так и".to_owned()],
                    observed: vec!["whitespace only".to_owned()],
                    span: candidate,
                }),
            );
            out.push(issue);
            break;
        }
    }
    Ok(out)
}
