// Chat, unlike the document profile, does not try to repair arbitrary
// prepositional phrases. Require a real government conflict first, then
// establish that one noun edit is sufficient. No suffix-based guesses.
fn reviewed_dative_frame(frame: &GovernmentFrame<'_>) -> bool {
    use crate::morph::Case;

    matches!(
        frame.governor.token.text,
        "согласно" | "Согласно" | "вопреки" | "Вопреки"
    ) && frame.expected_cases == [Case::Dative]
        && frame.observed_cases.contains(&Case::Genitive)
}

enum DativeGroup {
    Adjacent,
    WithModifier(Span),
}

fn review_dative_noun(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    frame: &GovernmentFrame<'_>,
) -> Option<Issue> {
    use crate::morph::{Animacy, Case, Grammeme};
    use crate::syntax::{DiagnosticConflict, DiagnosticFact, DiagnosticProof};

    let governor = &frame.governor.token;
    let head = &frame.dependent.token;
    let scope = dative_review_scope(ctx, frame)?;
    if !ctx
        .analysis
        .raw_surface_readings(governor.text)
        .iter()
        .any(|a| a.is_opencorpora() && a.pos == PartOfSpeech::Preposition)
        || !head.text.chars().all(|c| matches!(c, 'а'..='я' | 'ё'))
        || negation_protected(ctx, scope)
        || crate::engine::chat_unsafe_word_edges(ctx.text, scope)
    {
        return None;
    }

    // Don't let a project supplement or a pruned syntactic reading hide an
    // acceptable dative or a different lexical identity in the full index.
    let readings = ctx.analysis.raw_surface_readings(head.text);
    let observed = readings
        .iter()
        .find(|a| a.is_opencorpora() && a.features.case == Some(Case::Genitive))?;
    let lemma_id = observed.lemma_id.as_ref()?;
    let paradigm = observed.paradigm_id.as_ref()?;
    let number = observed.features.number?;
    let group = dative_group(ctx, frame, observed)?;
    for a in readings.iter() {
        if a.pos != PartOfSpeech::Noun
            || a.features.animacy != Some(Animacy::Inanimate)
            || a.has_grammeme(Grammeme::ProperName)
            || a.features.case == Some(Case::Dative)
            || a.lemma != observed.lemma
            || a.features.gender != observed.features.gender
            || (a.is_opencorpora()
                && (a.lemma_id.as_ref() != Some(lemma_id)
                    || a.paradigm_id.as_ref() != Some(paradigm)))
            || (head.text.contains('ё') && a.form != head.text)
        {
            return None;
        }
        // «решения» can be singular genitive or plural nominative /
        // accusative. In «важному решения» the adjective establishes singular.
        if a.features.number? != number {
            if matches!(group, DativeGroup::Adjacent) {
                return None;
            }
        } else if a.features.case != Some(Case::Genitive) {
            return None;
        }
    }

    let replacement = dative_form(ctx, head.text, observed)?;
    let mut issue = mk_issue(
        rule,
        ctx,
        head.span,
        format!(
            "После «{}» нужен дательный падеж: «{}».",
            lower_ru(governor.text),
            replacement
        ),
        Some(replacement.clone()),
    );
    issue.explanation = Some(
        "Предлог управляет дательным падежом (кому? чему?), а здесь стоит родительный.".into(),
    );
    issue.suggestion = Some(format!("Заменить «{}» на «{}».", head.text, replacement));
    let mut proof = government_frame_proof(frame)
        .for_editor_review(scope, ctx.text)
        .with_fact(DiagnosticFact::new(
            "opencorpora_lemma_id",
            lemma_id.as_str(),
            Some(head.span),
        ))
        .with_fact(DiagnosticFact::new(
            "opencorpora_paradigm_id",
            paradigm.as_str(),
            Some(head.span),
        ))
        .with_fact(DiagnosticFact::new(
            "case_change",
            "Genitive -> Dative",
            Some(head.span),
        ));
    if let DativeGroup::WithModifier(span) = group {
        proof = proof.with_fact(DiagnosticFact::new(
            "dative_modifier",
            &ctx.text[span.start..span.end],
            Some(span),
        ));
    }
    issue.proof = Some(proof.with_conflict(DiagnosticConflict {
        kind: DiagnosticProof::REVIEW_DATIVE_FORM.to_owned(),
        expected: vec![replacement],
        observed: vec![head.text.to_owned()],
        span: head.span,
    }));
    Some(issue)
}

/// A fronted phrase or an adjunct following a verb. A preceding nominal
/// could own «согласно» (short adjective) or be the dative complement of
/// postposed «вопреки»: «ожиданиям вопреки приказа не было».
fn dative_review_scope(ctx: &DetectorContext<'_>, frame: &GovernmentFrame<'_>) -> Option<Span> {
    let tokens = ctx.tokens();
    let mut scope = frame.span;
    let first = frame.governor.token_index.get();
    let last = frame.dependent.token_index.get();
    if let Some(prev) = expanded_previous_plain_word(tokens, first) {
        let readings = ctx.analysis.raw_surface_readings(prev.text);
        if !readings.iter().any(|a| a.is_opencorpora())
            || !readings
                .iter()
                .all(|a| a.pos == PartOfSpeech::Verb && a.features.tense.is_some())
        {
            return None;
        }
        scope.start = prev.span.start;
    }
    if scope.end - scope.start > 256
        || ctx.text[scope.start..scope.end]
            .chars()
            .any(|c| c.is_whitespace() && !matches!(c, ' ' | '\t' | '\u{a0}' | '\u{202f}'))
        || ctx.text[..scope.start].ends_with(['«', '“', '„', '"', '‘'])
    {
        return None;
    }
    // A reviewed noun must end on a word boundary, not inside an
    // expression («приказа%20...», «приказа:ключ», «приказа×2»).
    let tail = &ctx.text[scope.end..];
    if tail.starts_with(['%', '~', '×'])
        || tail
            .strip_prefix(':')
            .is_some_and(|rest| rest.starts_with(char::is_alphanumeric))
    {
        return None;
    }
    // Don't offer a partial edit for a coordinated or postmodified group.
    if let Some(next) = expanded_next_plain_word(tokens, last) {
        let next = tokens[next].text;
        if crate::syntax::is_coordination_conjunction(next)
            || ctx.analysis.raw_surface_readings(next).iter().any(|a| {
                government_full_modifier(a) && a.features.case == Some(crate::morph::Case::Genitive)
            })
        {
            return None;
        }
    }
    Some(scope)
}

/// No intervening token, or one already inflected adjective proving the
/// number of the target noun. A substantivized form such as «первому»
/// can be a complete complement; never extend it speculatively.
fn dative_group(
    ctx: &DetectorContext<'_>,
    frame: &GovernmentFrame<'_>,
    observed: &crate::morph::MorphAnalysis,
) -> Option<DativeGroup> {
    use crate::morph::{Case, Number};
    let tokens = ctx.tokens();
    let between =
        tokens.get(frame.governor.token_index.get() + 1..frame.dependent.token_index.get())?;
    if let [gap] = between
        && gap.kind == TokenKind::Whitespace
    {
        return Some(DativeGroup::Adjacent);
    }
    let [left, adjective, right] = between else {
        return None;
    };
    if left.kind != TokenKind::Whitespace
        || right.kind != TokenKind::Whitespace
        || adjective.kind != TokenKind::Word
        || !adjective.text.chars().all(|c| matches!(c, 'а'..='я' | 'ё'))
    {
        return None;
    }
    let readings = ctx.analysis.raw_surface_readings(adjective.text);
    if readings.iter().any(|a| {
        a.pos != PartOfSpeech::Adjective
            || !government_full_modifier(a)
            || a.has("Apro")
            || a.has("Subx")
            || a.has("Anum")
    }) {
        return None;
    }
    let mut dative = readings
        .iter()
        .filter(|a| a.features.case == Some(Case::Dative));
    if unique_value(dative.clone().map(|a| a.features.number))? != observed.features.number?
        || !dative.any(|a| {
            a.is_opencorpora()
                && (a.features.number == Some(Number::Plural)
                    || a.features.gender == observed.features.gender)
        })
    {
        return None;
    }
    Some(DativeGroup::WithModifier(adjective.span))
}

fn dative_form(
    ctx: &DetectorContext<'_>,
    surface: &str,
    observed: &crate::morph::MorphAnalysis,
) -> Option<String> {
    use crate::morph::{Case, MorphAnalysis};
    let fits = |candidate: &MorphAnalysis| {
        candidate.is_opencorpora()
            && candidate.lemma_id == observed.lemma_id
            && candidate.paradigm_id == observed.paradigm_id
            && candidate.features.number == observed.features.number
            && candidate.features.gender == observed.features.gender
            && candidate.features.animacy == observed.features.animacy
            && analysis_matches_government_target(candidate, observed, &[Case::Dative], &[])
    };
    let forms = ctx.morph.analyses_for_lemma(&observed.lemma);
    let mut candidates = forms.iter().filter(|a| fits(a));
    let first = candidates.next()?;
    if !candidates.all(|other| other.form == first.form) {
        return None;
    }
    let replacement = if surface.contains('ё') {
        first.form.clone()
    } else {
        first.form.replace('ё', "е")
    };
    // The lemma and surface indexes must agree. Never let a lemma-only
    // fixture license an unseen surface, even if it looks predictable.
    if surface == replacement
        || !ctx.morph.analyze(&replacement).iter().any(fits)
        || !ctx.morph.has_large_opencorpora()
    {
        return None;
    }
    Some(replacement)
}
