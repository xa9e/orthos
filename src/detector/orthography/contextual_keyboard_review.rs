// A virtual lexical alternative never becomes part of the live syntactic
// analysis. Otherwise one unconfirmed repair could license another.
fn review_contextual_keyboard_choice(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    token: &Token<'_>,
    context: &KeyboardVerbContext,
    choices: &[String; 2],
) -> Option<Issue> {
    use crate::lexical_lattice::{Decision, LexicalLattice, Origin};
    use crate::syntax::{
        DiagnosticConflict, DiagnosticFact, DiagnosticProof, DiagnosticProofKind, SyntaxConfidence,
    };
    let lattice = LexicalLattice::new(
        ctx.text,
        token.span,
        choices.iter().map(String::as_str),
        Origin::KeyboardNeighbor,
        false,
    )?;
    let Decision::Single(winner) = lattice.review(|candidate| context.classify(ctx, candidate)) else {
        return None;
    };
    let rejected = choices.iter().find(|c| c.as_str() != winner)?;
    let scope = Span::new(context.controller.start, token.span.end);
    let controller = ctx.text.get(context.controller.start..context.controller.end)?;
    // Apply protection to the evidence phrase as well as the edited word.
    if negation_protected(ctx, scope)
        || ctx.analysis.span_overlaps_grammar_opaque(scope)
        || ctx.analysis.is_metalinguistic_quote(scope)
        || crate::engine::chat_unsafe_word_edges(ctx.text, scope)
    {
        return None;
    }
    let replacement = preserve_cyrillic_case(token.text, winner);
    let mut issue = mk_issue(
        rule,
        ctx,
        token.span,
        format!("Возможная опечатка в глаголе после «{controller}»."),
        Some(replacement.clone()),
    );
    issue.explanation = Some(format!(
        "Обе формы возможны при промахе по соседней клавише, но только «{replacement}» согласуется с «{controller}»."
    ));
    issue.suggestion = Some(format!("Заменить на «{replacement}»."));
    issue.proof = Some(
        DiagnosticProof::new(DiagnosticProofKind::LexicalConflict, SyntaxConfidence::Strong)
            .for_fallback_review(scope, ctx.text)
            .with_fact(DiagnosticFact::new("keyboard_controller", controller, Some(context.controller)))
            .with_fact(DiagnosticFact::new("incompatible_keyboard_candidate", rejected, None))
            .with_fact(DiagnosticFact::new("edit_operation", "keyboard_neighbor_agreement", None))
            .with_conflict(DiagnosticConflict {
                kind: "keyboard_neighbor_subject_agreement".to_owned(),
                expected: vec![replacement],
                observed: vec![token.text.to_owned()],
                span: token.span,
            }),
    );
    Some(issue)
}
