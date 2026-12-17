// In Chat the unit of review is the pronoun alone, never the noun phrase.
// Intersect case and agreement on a single dictionary reading; case ambiguity
// in the observed form is not evidence for changing its antecedent.
fn review_relative_forms(rule: &Rule, ctx: &DetectorContext<'_>) -> Vec<Issue> {
    if !ctx.morph.has_large_opencorpora() {
        return Vec::new();
    }
    ctx.tokens()
        .iter()
        .enumerate()
        .filter(|(_, token)| token.kind == TokenKind::Word && token.text.starts_with("котор"))
        .filter_map(|(index, token)| review_relative_form(rule, ctx, index, token))
        .collect()
}

fn review_relative_form(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    index: usize,
    token: &Token<'_>,
) -> Option<Issue> {
    use crate::morph::{Case, Gender, MorphAnalysis, Number};
    use crate::syntax::{
        DiagnosticConflict, DiagnosticFact, DiagnosticProof, DiagnosticProofKind, SyntaxConfidence,
        relative_review,
    };

    let observed = ctx.analysis.raw_surface_readings(token.text);
    let pronoun = observed.iter().find(|a| {
        a.is_opencorpora()
            && a.lemma == "который"
            && a.pos.can_modify_noun()
            && a.form == token.text
    })?;
    let lemma_id = pronoun.lemma_id.as_ref()?;
    let paradigm_id = pronoun.paradigm_id.as_ref()?;
    let target = relative_review::resolve(ctx.analysis, index)?;
    if target.scope.end - target.scope.start > 384
        || negation_protected(ctx, target.scope)
        || ctx.analysis.span_overlaps_grammar_opaque(target.scope)
        || crate::engine::chat_unsafe_word_edges(ctx.text, target.scope)
        || ctx.text[target.scope.start..target.scope.end]
            .chars()
            .any(|c| c.is_whitespace() && !matches!(c, ' ' | '\t' | '\u{a0}' | '\u{202f}'))
    {
        return None;
    }
    let sensitive = target.case == Case::Accusative
        && (target.number == Number::Plural || target.gender == Some(Gender::Masculine));
    if sensitive && target.animacy.is_none() {
        return None;
    }
    let fits = |a: &MorphAnalysis| {
        a.lemma == pronoun.lemma
            && a.pos.can_modify_noun()
            && a.features.case == Some(target.case)
            && a.features.number == Some(target.number)
            && target.gender.is_none_or(|g| a.features.gender == Some(g))
            && (!sensitive || a.features.animacy == target.animacy)
    };
    if observed.iter().any(fits) {
        return None;
    }
    let same_form = |a: &MorphAnalysis| {
        a.is_opencorpora()
            && a.lemma_id.as_ref() == Some(lemma_id)
            && a.paradigm_id.as_ref() == Some(paradigm_id)
            && fits(a)
    };
    let forms = ctx.morph.analyses_for_lemma(&pronoun.lemma);
    let mut candidates = forms.iter().filter(|a| same_form(a));
    let replacement = candidates.next()?.form.clone();
    if candidates.any(|a| a.form != replacement)
        || replacement == token.text
        || !ctx
            .analysis
            .raw_surface_readings(&replacement)
            .iter()
            .any(same_form)
    {
        return None;
    }
    let mut issue = mk_issue(
        rule,
        ctx,
        token.span,
        format!("Проверьте форму местоимения: «{replacement}»."),
        Some(replacement.clone()),
    );
    let mut proof = DiagnosticProof::new(
        DiagnosticProofKind::GovernmentConflict,
        SyntaxConfidence::Strong,
    )
    .for_editor_review(target.scope, ctx.text)
    .with_fact(DiagnosticFact::new(
        "relative_role",
        target.role,
        Some(token.span),
    ))
    .with_fact(DiagnosticFact::new(
        "relative_expected_case",
        format!("{:?}", target.case),
        Some(token.span),
    ))
    .with_fact(DiagnosticFact::new(
        "opencorpora_lemma_id",
        lemma_id.as_str(),
        Some(token.span),
    ));
    for (key, i) in [
        ("antecedent", Some(target.head)),
        ("relative_governor", Some(target.governor)),
        ("relative_predicate", Some(target.predicate)),
        ("relative_subject", target.subject),
        ("relative_auxiliary", target.auxiliary),
        ("relative_clause_tail", target.clause_tail),
    ] {
        if let Some(i) = i {
            let word = &ctx.tokens()[i];
            proof = proof.with_fact(DiagnosticFact::new(key, word.text, Some(word.span)));
        }
    }
    issue.proof = Some(proof.with_conflict(DiagnosticConflict {
        kind: DiagnosticProof::REVIEW_RELATIVE_FORM.to_owned(),
        expected: vec![replacement],
        observed: vec![token.text.to_owned()],
        span: token.span,
    }));
    Some(issue)
}
