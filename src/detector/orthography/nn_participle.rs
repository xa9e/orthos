#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FullParticipleNnEvidence {
    UnambiguousMorphology,
    ProvenDependentPhrase,
    LexicalSafeList,
}

fn full_participle_double_n_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    safe_replacements: &[String],
    message: &str,
) -> Result<Vec<Issue>> {
    let tokens = ctx.tokens();
    let lexical_safe = prepared_replacement_map(ctx, safe_replacements);
    let mut out = Vec::new();

    for (index, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::Word
            || ctx.analysis.span_overlaps_technical(token.span)
            || ctx.analysis.span_overlaps_grammar_opaque(token.span)
        {
            continue;
        }

        let normalized = lower_ru(token.text);
        if !crate::morph::prefer_project_analyses(ctx.morph.analyze(&normalized)).is_empty() {
            continue;
        }

        if let Some(replacement) = lexical_safe.get(&normalized) {
            if is_single_n_to_double_n_edit(&normalized, replacement) {
                let fixed = match_case(token.text, replacement);
                let mut issue = mk_issue(rule, ctx, token.span, message.to_owned(), Some(fixed));
                issue.proof = Some(full_participle_double_n_proof(
                    token,
                    replacement,
                    FullParticipleNnEvidence::LexicalSafeList,
                    None,
                ));
                out.push(issue);
            }
            continue;
        }

        let mut candidates = Vec::new();
        for candidate in singleton_n_doubling_candidates(&normalized) {
            if !has_selected_participle_double_n_pattern(&candidate) {
                continue;
            }
            let analyses = crate::morph::prefer_project_analyses(ctx.morph.analyze(&candidate));
            if analyses.is_empty() {
                continue;
            }

            let full_passive = analyses
                .iter()
                .filter(|analysis| is_full_passive_participle(analysis))
                .cloned()
                .collect::<Vec<_>>();
            if full_passive.is_empty() {
                continue;
            }

            if analyses.iter().all(is_full_passive_participle) {
                candidates.push((
                    candidate,
                    FullParticipleNnEvidence::UnambiguousMorphology,
                    None,
                ));
                continue;
            }

            let only_participle_or_full_adjective = analyses.iter().all(|analysis| {
                is_full_passive_participle(analysis)
                    || (analysis.pos == crate::morph::PartOfSpeech::Adjective
                        && analysis.features.adjective_form
                            == Some(crate::morph::AdjectiveForm::Full))
            });
            if !only_participle_or_full_adjective {
                continue;
            }

            if let Some((dependent_span, dependent_kind, head_index)) =
                proven_participle_dependency_and_head(tokens, index, ctx.morph, &full_passive)
            {
                candidates.push((
                    candidate,
                    FullParticipleNnEvidence::ProvenDependentPhrase,
                    Some((dependent_span, dependent_kind, tokens[head_index].span)),
                ));
            }
        }

        if candidates.len() != 1 {
            continue;
        }
        let (candidate, evidence, dependency) = candidates.pop().expect("one candidate");
        let fixed = match_case(token.text, &candidate);
        let mut issue = mk_issue(rule, ctx, token.span, message.to_owned(), Some(fixed));
        issue.proof = Some(full_participle_double_n_proof(
            token,
            &candidate,
            evidence,
            dependency,
        ));
        out.push(issue);
    }

    Ok(out)
}

fn singleton_n_doubling_candidates(surface: &str) -> BTreeSet<String> {
    let chars = surface.chars().collect::<Vec<_>>();
    let mut out = BTreeSet::new();
    for (index, ch) in chars.iter().enumerate() {
        if *ch != 'н'
            || index.checked_sub(1).is_some_and(|prev| chars[prev] == 'н')
            || chars.get(index + 1).is_some_and(|next| *next == 'н')
        {
            continue;
        }
        let mut candidate = String::with_capacity(surface.len() + 'н'.len_utf8());
        for (candidate_index, candidate_ch) in chars.iter().enumerate() {
            candidate.push(*candidate_ch);
            if candidate_index == index {
                candidate.push('н');
            }
        }
        out.insert(candidate);
    }
    out
}

fn has_selected_participle_double_n_pattern(surface: &str) -> bool {
    ["анн", "янн", "енн", "ённ", "ованн", "ёванн", "еванн"]
        .iter()
        .any(|pattern| surface.contains(pattern))
}

fn is_full_passive_participle(analysis: &crate::morph::MorphAnalysis) -> bool {
    analysis.pos == crate::morph::PartOfSpeech::Participle
        && analysis.features.adjective_form == Some(crate::morph::AdjectiveForm::Full)
        && analysis.features.voice == Some(crate::morph::Voice::Passive)
}

fn is_single_n_to_double_n_edit(source: &str, target: &str) -> bool {
    if target.chars().count() != source.chars().count() + 1 {
        return false;
    }
    singleton_n_doubling_candidates(source).contains(&lower_ru(target))
}

fn full_participle_double_n_proof(
    token: &Token<'_>,
    candidate: &str,
    evidence: FullParticipleNnEvidence,
    dependency: Option<(Span, &'static str, Span)>,
) -> crate::syntax::DiagnosticProof {
    let mut proof = crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::LexicalConflict,
        crate::syntax::SyntaxConfidence::Strong,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "nn_candidate",
        candidate,
        Some(token.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "nn_evidence",
        match evidence {
            FullParticipleNnEvidence::UnambiguousMorphology => "full_passive_participle",
            FullParticipleNnEvidence::ProvenDependentPhrase => "dependent_participle_phrase",
            FullParticipleNnEvidence::LexicalSafeList => "explicit_lexical_safe_list",
        },
        Some(token.span),
    ));

    if let Some((dependent_span, dependent_kind, head_span)) = dependency {
        proof = proof
            .with_fact(crate::syntax::DiagnosticFact::new(
                "dependent_kind",
                dependent_kind,
                Some(dependent_span),
            ))
            .with_fact(crate::syntax::DiagnosticFact::new(
                "participle_head",
                "agreeing_noun",
                Some(head_span),
            ));
    }

    proof.with_conflict(crate::syntax::DiagnosticConflict {
        kind: "full_participle_double_n".to_owned(),
        expected: vec!["double_n".to_owned()],
        observed: vec!["single_n".to_owned()],
        span: token.span,
    })
}
