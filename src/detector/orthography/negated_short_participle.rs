fn negated_short_participle_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for token in ctx.word_tokens() {
        if ctx.analysis.span_overlaps_technical(token.span)
            || ctx.analysis.span_overlaps_grammar_opaque(token.span)
        {
            continue;
        }
        let Some(base) = fused_ne_short_passive_participle(token.text, ctx.morph) else {
            continue;
        };
        let replacement = match_case(token.text, &format!("не {base}"));
        let mut issue = mk_issue(rule, ctx, token.span, message.to_owned(), Some(replacement));
        issue.proof = Some(short_participle_ne_proof(token, &base));
        out.push(issue);
    }
    Ok(out)
}

fn negated_short_participle_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for token in ctx.word_tokens() {
        if ctx.analysis.span_overlaps_technical(token.span)
            || ctx.analysis.span_overlaps_grammar_opaque(token.span)
        {
            continue;
        }
        // The seed owns unknown fused forms; this branch is strictly complementary.
        if fused_ne_short_passive_participle(token.text, ctx.morph).is_some() {
            continue;
        }
        let normalized = lower_ru(token.text);
        let Some(base) = normalized.strip_prefix("не") else {
            continue;
        };
        if base.chars().count() < 3 || !proven_short_passive_participle(base, ctx.morph) {
            continue;
        }
        let fused = crate::morph::prefer_project_analyses(ctx.morph.analyze(&normalized));
        if !analyses_prove_short_passive_participle(&fused) {
            continue;
        }
        let replacement = match_case(token.text, &format!("не {base}"));
        let mut issue = mk_issue(rule, ctx, token.span, message.to_owned(), Some(replacement));
        issue.proof = Some(short_participle_ne_proof(token, base));
        out.push(issue);
    }
    Ok(out)
}

fn short_participle_single_n_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();
    for (index, token) in ctx.word_tokens().iter().enumerate() {
        if ctx.analysis.span_overlaps_technical(token.span)
            || ctx.analysis.span_overlaps_grammar_opaque(token.span)
        {
            continue;
        }
        let Some((candidate, proof)) = short_passive_participle_single_n_candidate(ctx, index)
        else {
            continue;
        };
        let replacement = match_case(token.text, &candidate);
        let mut issue = mk_issue(rule, ctx, token.span, message.to_owned(), Some(replacement));
        issue.proof = Some(proof);
        out.push(issue);
    }
    Ok(out)
}

fn fused_ne_short_passive_participle(
    surface: &str,
    morph: &dyn MorphAnalyzer,
) -> Option<String> {
    let normalized = lower_ru(surface);
    let base = normalized.strip_prefix("не")?;
    if base.chars().count() < 3 || !morph.analyze(&normalized).is_empty() {
        return None;
    }
    proven_short_passive_participle(base, morph).then(|| base.to_owned())
}

fn short_passive_participle_single_n_candidate(
    ctx: &DetectorContext<'_>,
    index: usize,
) -> Option<(String, crate::syntax::DiagnosticProof)> {
    let token = &ctx.word_tokens()[index];
    let normalized = lower_ru(token.text);
    if !normalized.contains("нн") || !ctx.morph.analyze(&normalized).is_empty() {
        return None;
    }
    let mut candidates = BTreeMap::new();
    for (n, _) in normalized.match_indices("нн") {
        let mut candidate = normalized.clone();
        candidate.remove(n);
        let raw = ctx.morph.analyze(&candidate);
        if let Some(proof) = review_supplemented_participle(ctx, index, &candidate, &raw) {
            candidates.insert(candidate, proof);
        } else if analyses_prove_short_passive_participle(&crate::morph::prefer_project_analyses(raw)) {
            let proof = short_participle_single_n_proof(token, &candidate);
            candidates.insert(candidate, proof);
        }
    }
    if candidates.len() != 1 {
        return None;
    }
    candidates.into_iter().next()
}

// Curated PRTS rows may omit voice. Do not infer it globally: this rule alone
// can use the original passive witness for the same dictionary inflection,
// and only as a suggestion supported by an independently analysed subject.
fn review_supplemented_participle(
    ctx: &DetectorContext<'_>,
    index: usize,
    candidate: &str,
    raw: &[crate::morph::MorphAnalysis],
) -> Option<crate::syntax::DiagnosticProof> {
    use crate::morph::{Tense, Voice, analysis_is_project_curated};
    use crate::syntax::{DiagnosticConflict, DiagnosticFact};

    if !raw.iter().any(analysis_is_project_curated)
        || !ctx.morph.has_large_opencorpora()
        || !analyses_prove_short_passive_participle(raw)
    {
        return None;
    }
    let witness = raw.iter().find(|a| a.is_opencorpora())?;
    let lemma_id = witness.lemma_id.as_ref()?;
    let paradigm_id = witness.paradigm_id.as_ref()?;
    if !raw.iter().all(|a| {
        // A missing ё may have been folded on input («включен»), but
        // never replace a user's explicit ё or change anything except н.
        (a.form == candidate || (!candidate.contains('ё') && crate::text::fold_yo(&a.form) == candidate))
            && a.lemma == witness.lemma
            && a.features.tense == Some(Tense::Past)
            && a.agreement_signature() == witness.agreement_signature()
            && ((analysis_is_project_curated(a) && a.features.voice.is_none())
                || (a.is_opencorpora()
                    && a.lemma_id.as_ref() == Some(lemma_id)
                    && a.paradigm_id.as_ref() == Some(paradigm_id)
                    && a.features.voice == Some(Voice::Passive)))
    }) {
        return None;
    }

    let words = ctx.word_tokens();
    let token = &words[index];
    let subject = words.get(index.checked_sub(1)?)?;
    let (stem, ending) = token.text.rsplit_once("нн")?;
    let tail = &ctx.text[token.span.end..];
    // An unclosed «выполненн...» can still become a full participle. No
    // repeated-letter editing inside the stem or on a longer run of н.
    if !matches!(ending, "" | "а" | "о" | "ы")
        || stem.contains("нн")
        || stem.ends_with('н')
        || !token.text.chars().all(|c| matches!(c, 'а'..='я' | 'ё'))
        || !tail.starts_with([' ', '\t', '\u{a0}', '\u{202f}', '.', '!', '?', ',', ';'])
        || tail.starts_with("..")
        || !short_participle_subject(ctx, subject, token, raw)
    {
        return None;
    }

    let scope = Span::new(subject.span.start, token.span.end);
    Some(
        short_participle_single_n_proof(token, candidate)
            .for_editor_review(scope, ctx.text)
            .with_fact(DiagnosticFact::new("subject", subject.text, Some(subject.span)))
            .with_fact(DiagnosticFact::new(
                "opencorpora_lemma_id",
                lemma_id.as_str(),
                Some(token.span),
            ))
            .with_conflict(DiagnosticConflict {
                kind: "short_participle_single_n".to_owned(),
                expected: vec![candidate.to_owned()],
                observed: vec![token.text.to_owned()],
                span: token.span,
            }),
    )
}

fn short_participle_subject(
    ctx: &DetectorContext<'_>,
    subject: &Token<'_>,
    token: &Token<'_>,
    predicates: &[crate::morph::MorphAnalysis],
) -> bool {
    use crate::morph::{AgreementRelationKind, Case, Grammeme, agreement_reading_support};

    let gap = &ctx.text[subject.span.end..token.span.start];
    let scope = Span::new(subject.span.start, token.span.end);
    let prefix = ctx.text[..scope.start].trim_end_matches([' ', '\t', '\u{a0}', '\u{202f}']);
    // A sentence-initial noun may be syncretic nom/acc («задание»).
    // After a verb or a preposition that accusative could instead be an object.
    if (!prefix.is_empty() && !prefix.ends_with(['.', '!', '?', '\n', '\r']))
        || !(1..=32).contains(&gap.len())
        || !gap.chars().all(|c| matches!(c, ' ' | '\t' | '\u{a0}' | '\u{202f}'))
        || subject.text.chars().skip(1).any(|c| !c.is_lowercase())
        || negation_protected(ctx, scope)
        || ctx.analysis.span_overlaps_grammar_opaque(scope)
        || crate::engine::chat_unsafe_word_edges(ctx.text, scope)
    {
        return false;
    }
    let readings = ctx.analysis.raw_surface_readings(subject.text);
    let Some(noun) = readings.iter().find(|a| {
        a.is_opencorpora() && a.features.case == Some(Case::Nominative)
    }) else {
        return false;
    };
    readings.iter().all(|a| {
        a.pos == PartOfSpeech::Noun
            && !a.has_grammeme(Grammeme::ProperName)
            && a.lemma == noun.lemma
            && a.features.number == noun.features.number
            && a.features.gender == noun.features.gender
            && matches!(a.features.case, Some(Case::Nominative | Case::Accusative))
    }) && agreement_reading_support(
        AgreementRelationKind::SubjectPredicate,
        std::slice::from_ref(noun),
        predicates,
    ).compatible_pairs == predicates.len()
}

fn proven_short_passive_participle(surface: &str, morph: &dyn MorphAnalyzer) -> bool {
    let analyses = crate::morph::prefer_project_analyses(morph.analyze(surface));
    analyses_prove_short_passive_participle(&analyses)
}

fn analyses_prove_short_passive_participle(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Participle
                && analysis.features.adjective_form == Some(crate::morph::AdjectiveForm::Short)
                && analysis.features.voice != Some(crate::morph::Voice::Active)
        })
        && analyses
            .iter()
            .any(|analysis| analysis.features.voice == Some(crate::morph::Voice::Passive))
}

fn short_participle_ne_proof(
    token: &Token<'_>,
    base: &str,
) -> crate::syntax::DiagnosticProof {
    crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::LexicalConflict,
        crate::syntax::SyntaxConfidence::Strong,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "short_passive_participle_base",
        base,
        Some(token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "adjective_form",
        "short",
        Some(token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "voice",
        "passive",
        Some(token.span),
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "negated_short_participle".to_owned(),
        expected: vec!["separate_ne".to_owned()],
        observed: vec!["fused_ne".to_owned()],
        span: token.span,
    })
}

fn short_participle_single_n_proof(
    token: &Token<'_>,
    candidate: &str,
) -> crate::syntax::DiagnosticProof {
    crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::LexicalConflict,
        crate::syntax::SyntaxConfidence::Strong,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "short_passive_participle_candidate",
        candidate,
        Some(token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "adjective_form",
        "short",
        Some(token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "voice",
        "passive",
        Some(token.span),
    ))
    .with_conflict(crate::syntax::DiagnosticConflict {
        kind: "short_participle_single_n".to_owned(),
        expected: vec!["single_n".to_owned()],
        observed: vec!["double_n".to_owned()],
        span: token.span,
    })
}
