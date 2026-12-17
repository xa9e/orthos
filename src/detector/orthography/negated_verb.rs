fn negated_verb_spacing_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    let words = ctx.word_tokens();
    for (index, token) in words.iter().enumerate() {
        if !matches!(token.text.get(.."не".len()), Some("не" | "Не" | "НЕ")) {
            continue;
        }
        if let Some(suggestion) = split_negated_verb_candidate(token.text, ctx.morph) {
            if !negation_protected(ctx, token.span) {
                out.push(mk_issue(
                    rule,
                    ctx,
                    token.span,
                    message.to_owned(),
                    Some(suggestion.replacement),
                ));
            }
        } else if index != 0
            && let Some(issue) = review_negated_verb(rule, ctx, &words[index - 1], token)
        {
            out.push(issue);
        }
    }
    Ok(out)
}

fn negation_protected(ctx: &DetectorContext<'_>, span: Span) -> bool {
    let identifier = |(_, c): (usize, char)| {
        c.is_alphanumeric() || matches!(c, '@' | '#' | '_' | '/' | '\\' | '=' | '`')
    };
    // Explicit rule filters bypass the Chat-level identifier guard. Protect
    // dotted components here too, but allow a sentence-final full stop.
    let dotted_atom = ctx.text[span.end..]
        .strip_prefix('.')
        .and_then(|s| s.chars().next())
        .is_some_and(|c| c.is_alphanumeric())
        || ctx.text[..span.start]
            .strip_suffix('.')
            .and_then(|s| s.chars().next_back())
            .is_some_and(|c| c.is_alphanumeric());
    dotted_atom
        || char_before(ctx.text, span.start).is_some_and(identifier)
        || char_after(ctx.text, span.end).is_some_and(identifier)
        || ctx.analysis.span_overlaps_technical(span)
        || ctx.analysis.is_metalinguistic_quote(span)
        || negation_quoted_example(&ctx.text[..span.start])
}

// The highlighted span starts at the verb, but a quoted example can start
// at «ты». Check the local cue before the whole construction as well.
// Ordinary speech («он сказал: …») remains eligible.
fn negation_quoted_example(prefix: &str) -> bool {
    let Some(before) = prefix.strip_suffix(['«', '“', '„', '"', '‘']) else {
        return false;
    };
    let cue = before
        .trim_end_matches([' ', '\t', ':'])
        .rsplit(|c: char| !c.is_alphabetic())
        .next()
        .unwrap_or("");
    matches!(
        lower_ru(cue).as_str(),
        "слово"
            | "слова"
            | "слове"
            | "написание"
            | "опечатка"
            | "ошибка"
            | "фраза"
            | "фразу"
            | "фразе"
            | "фразы"
            | "пример"
            | "примере"
            | "выражение"
            | "выражения"
            | "выражении"
            | "вариант"
    )
}

fn review_negated_verb(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    subject: &Token<'_>,
    token: &Token<'_>,
) -> Option<Issue> {
    use crate::syntax::{
        DiagnosticConflict, DiagnosticFact, DiagnosticProof, DiagnosticProofKind, SyntaxConfidence,
    };

    // The controller and the target must be adjacent on the same logical line.
    // Never search past another participant, punctuation or an opaque region.
    let gap = &ctx.text[subject.span.end..token.span.start];
    if !matches!(subject.text, "ты" | "Ты" | "ТЫ")
        || gap.is_empty()
        || gap.len() > 32
        || !gap
            .chars()
            .all(|c| matches!(c, ' ' | '\t' | '\u{a0}' | '\u{202f}'))
    {
        return None;
    }
    let scope = Span::new(subject.span.start, token.span.end);
    if negation_protected(ctx, scope) || ctx.analysis.is_metalinguistic_quote(token.span) {
        return None;
    }
    let candidate =
        crate::morph::review_negated_second_person(subject.text, token.text, ctx.morph)?;
    let explanation = "«Не» пишется отдельно от глагола. Во втором лице единственного числа после «ш» нужен «ь», в том числе перед «-ся».";
    let mut issue = mk_issue(
        rule,
        ctx,
        token.span,
        format!("Возможно, вы имели в виду «{}».", candidate.replacement),
        Some(candidate.replacement.clone()),
    );
    issue.explanation = Some(explanation.to_owned());
    issue.suggestion = Some("Отделить «не» и добавить мягкий знак.".to_owned());
    issue.proof = Some(
        DiagnosticProof::new(
            DiagnosticProofKind::LexicalConflict,
            SyntaxConfidence::Strong,
        )
        .for_editor_review(scope, &ctx.text[scope.start..scope.end])
        .with_fact(DiagnosticFact::new(
            "subject_2sg",
            subject.text,
            Some(subject.span),
        ))
        .with_fact(DiagnosticFact::new(
            "opencorpora_verb_2sg",
            candidate.lexical_base,
            None,
        ))
        .with_conflict(DiagnosticConflict {
            kind: "negated_second_person_missing_space_and_soft_sign".to_owned(),
            expected: vec![candidate.replacement],
            observed: vec![token.text.to_owned()],
            span: token.span,
        }),
    );
    Some(issue)
}
