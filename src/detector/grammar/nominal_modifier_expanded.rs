const EXPANDED_MAX_MODIFIERS: usize = 4;

fn nominal_modifier_agreement_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = expanded_preposed_modifier_issues(rule, ctx, message);
    out.extend(expanded_postposed_modifier_issues(rule, ctx, message));
    out.sort_by_key(|issue| (issue.span.start, issue.span.end));
    out.dedup_by(|left, right| left.span == right.span && left.rule_id == right.rule_id);
    Ok(out)
}

fn expanded_preposed_modifier_issues(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Vec<Issue> {
    let word_indices = expanded_word_token_indices(ctx.tokens());
    let mut out = Vec::new();

    for head_word_pos in 0..word_indices.len() {
        let head_index = word_indices[head_word_pos];
        let head_token = &ctx.tokens()[head_index];
        let Some(head_analyses) = expanded_safe_noun_analyses(ctx, head_token) else {
            continue;
        };

        let mut modifiers = Vec::new();
        let mut bridge_index = None;
        let mut cursor = head_word_pos;
        while cursor > 0 && modifiers.len() < EXPANDED_MAX_MODIFIERS {
            let previous_word_pos = cursor - 1;
            let previous_index = word_indices[previous_word_pos];
            let current_index = word_indices[cursor];
            if !expanded_plain_gap(ctx.tokens(), previous_index, current_index) {
                break;
            }
            if crate::syntax::syntax_modifier_is_fixed_prepositional_complement(ctx.tokens(), previous_index) {
                break;
            }
            let previous = &ctx.tokens()[previous_index];
            if let Some(analyses) = expanded_safe_modifier_analyses(ctx, previous) {
                if relative_pronoun_owns_clause_slot(ctx, previous_index, &analyses) {
                    break;
                }
                modifiers.push((previous_index, analyses));
                cursor = previous_word_pos;
                continue;
            }
            if bridge_index.is_none() && expanded_allowed_latin_bridge(previous.text) {
                bridge_index = Some(previous_index);
                cursor = previous_word_pos;
                continue;
            }
            break;
        }

        if modifiers.is_empty() {
            continue;
        }
        modifiers.reverse();
        let first_modifier_index = modifiers[0].0;
        let group_span = Span::new(
            ctx.tokens()[first_modifier_index].span.start,
            head_token.span.end,
        );

        if let Some(bridge) = bridge_index {
            // A Latin atom is licensed only as an internal technical label:
            // `новая API схема`, not as a putative nominal head or a sentence-initial foreign noun.
            if !modifiers.iter().any(|(index, _)| *index < bridge) {
                continue;
            }
        }
        let expanded_shape = modifiers.len() >= 2
            || bridge_index.is_some()
            || expanded_head_is_technical(&head_analyses);
        if !expanded_shape
            || expanded_preposed_context_is_blocked(ctx, group_span, head_token.span)
        {
            continue;
        }

        let robust_conflicts = modifiers
            .iter()
            .filter(|(_, analyses)| expanded_robust_adj_noun_conflict(analyses, &head_analyses))
            .count();
        if robust_conflicts == 0 {
            continue;
        }

        for (modifier_index, modifier_analyses) in &modifiers {
            if !expanded_robust_adj_noun_conflict(modifier_analyses, &head_analyses)
                || expanded_existing_modifier_edge_owns_pair(
                    ctx,
                    ctx.tokens()[*modifier_index].span,
                    head_token.span,
                )
                || crate::morph::adjective_government_allows_nominal_complement(
                    modifier_analyses,
                    &head_analyses,
                )
            {
                continue;
            }
            let span = Span::new(ctx.tokens()[*modifier_index].span.start, head_token.span.end);
            let edge = expanded_synthetic_modifier_edge(
                ctx,
                *modifier_index,
                head_index,
                modifier_analyses,
                &head_analyses,
                span,
            );
            if !edge.is_conflict() {
                continue;
            }
            let replacement = (robust_conflicts == 1)
                .then(|| modifier_head_replacement(ctx, &edge))
                .flatten();
            let mut issue = mk_issue(rule, ctx, span, message.to_owned(), replacement);
            issue.proof = Some(agreement_edge_proof(&edge));
            out.push(issue);
        }
    }
    out
}

fn expanded_postposed_modifier_issues(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Vec<Issue> {
    let word_indices = expanded_word_token_indices(ctx.tokens());
    let mut out = Vec::new();

    for pair in word_indices.windows(2) {
        let head_index = pair[0];
        let modifier_index = pair[1];
        let head_token = &ctx.tokens()[head_index];
        let modifier_token = &ctx.tokens()[modifier_index];
        if !expanded_confident_postposed_gap(ctx, head_token.span, modifier_token.span) {
            continue;
        }
        let Some(head_analyses) = expanded_safe_noun_analyses(ctx, head_token) else {
            continue;
        };
        let Some(modifier_analyses) = expanded_safe_modifier_analyses(ctx, modifier_token) else {
            continue;
        };
        if !expanded_robust_adj_noun_conflict(&modifier_analyses, &head_analyses)
            || crate::morph::adjective_government_allows_nominal_complement(
                &modifier_analyses,
                &head_analyses,
            )
        {
            continue;
        }
        let span = Span::new(head_token.span.start, modifier_token.span.end);
        if ctx.analysis.span_overlaps_grammar_opaque(span) {
            continue;
        }
        let edge = expanded_synthetic_modifier_edge(
            ctx,
            modifier_index,
            head_index,
            &modifier_analyses,
            &head_analyses,
            span,
        );
        if !edge.is_conflict() {
            continue;
        }
        let replacement = modifier_head_replacement(ctx, &edge);
        let mut issue = mk_issue(rule, ctx, span, message.to_owned(), replacement);
        issue.proof = Some(agreement_edge_proof(&edge));
        out.push(issue);
    }
    out
}

fn expanded_word_token_indices(tokens: &[Token<'_>]) -> Vec<usize> {
    tokens
        .iter()
        .enumerate()
        .filter_map(|(index, token)| (token.kind == TokenKind::Word).then_some(index))
        .collect()
}

fn expanded_plain_gap(tokens: &[Token<'_>], left: usize, right: usize) -> bool {
    let Some(gap) = tokens.get(left + 1..right) else {
        return false;
    };
    !gap.is_empty()
        && gap.iter().all(|token| {
            token.kind == TokenKind::Whitespace
                && !token.text.contains('\n')
                && !token.text.contains('\r')
        })
}

fn expanded_safe_modifier_analyses(
    ctx: &DetectorContext<'_>,
    token: &Token<'_>,
) -> Option<Vec<crate::morph::MorphAnalysis>> {
    if !has_cyrillic(token.text) || has_latin(token.text) {
        return None;
    }
    let raw = ctx.analysis.raw_surface_readings(token.text).into_owned();
    let preferred = crate::morph::preferred_project_analysis_refs(&raw);
    if preferred.is_empty()
        || preferred.iter().any(|analysis| {
            analysis.pos == PartOfSpeech::Participle
                || analysis.features.normalized_tags.contains("prtf")
                || analysis.features.normalized_tags.contains("prts")
                || analysis.pos != PartOfSpeech::Adjective
                || analysis.features.adjective_form != Some(crate::morph::AdjectiveForm::Full)
                || matches!(analysis.features.degree, Some(crate::morph::Degree::Comparative))
                || analysis.features.case.is_none()
                || analysis.features.number.is_none()
                || (analysis.features.number == Some(crate::morph::Number::Singular)
                    && analysis.features.gender.is_none())
        })
    {
        return None;
    }
    let lemmas = preferred
        .iter()
        .map(|analysis| analysis.lemma.as_str())
        .collect::<BTreeSet<_>>();
    (lemmas.len() == 1).then(|| preferred.into_iter().cloned().collect())
}

fn expanded_safe_noun_analyses(
    ctx: &DetectorContext<'_>,
    token: &Token<'_>,
) -> Option<Vec<crate::morph::MorphAnalysis>> {
    if !token
        .text
        .chars()
        .all(|ch| matches!(ch, '\u{0400}'..='\u{052F}'))
        || expanded_surface_looks_like_abbreviation(token.text)
        || (expanded_surface_starts_uppercase(token.text)
            && !expanded_word_is_sentence_initial(ctx, token))
    {
        return None;
    }
    let raw = ctx.analysis.raw_surface_readings(token.text).into_owned();
    let preferred = crate::morph::preferred_project_analysis_refs(&raw);
    if preferred.is_empty()
        || preferred.iter().any(|analysis| {
            analysis.pos != PartOfSpeech::Noun
                || analysis.features.case.is_none()
                || analysis.features.number.is_none()
                || (analysis.features.number == Some(crate::morph::Number::Singular)
                    && analysis.features.gender.is_none())
                || analysis.features.grammemes.contains(&crate::morph::Grammeme::ProperName)
                || analysis.features.grammemes.contains(&crate::morph::Grammeme::Abbreviation)
                || analysis.features.grammemes.contains(&crate::morph::Grammeme::Indeclinable)
        })
    {
        return None;
    }
    let lemmas = preferred
        .iter()
        .map(|analysis| analysis.lemma.as_str())
        .collect::<BTreeSet<_>>();
    (lemmas.len() == 1).then(|| preferred.into_iter().cloned().collect())
}

fn expanded_robust_adj_noun_conflict(
    modifiers: &[crate::morph::MorphAnalysis],
    heads: &[crate::morph::MorphAnalysis],
) -> bool {
    !modifiers.is_empty()
        && !heads.is_empty()
        && modifiers.iter().all(|modifier| {
            heads
                .iter()
                .all(|head| !crate::morph::can_agree_as_adj_noun(modifier, head))
        })
}

fn expanded_head_is_technical(heads: &[crate::morph::MorphAnalysis]) -> bool {
    heads.iter().any(|analysis| {
        analysis
            .source_id
            .as_ref()
            .is_some_and(|source| source.as_str().starts_with("project.technical_"))
    })
}

fn expanded_allowed_latin_bridge(value: &str) -> bool {
    crate::technical::is_pure_latin_word(value)
        && !value.contains(['-', '‑', '–'])
        && (crate::technical::is_common_technical_abbreviation(value)
            || crate::technical::is_known_technical_name_atom(value))
}

fn expanded_surface_looks_like_abbreviation(value: &str) -> bool {
    let letters = value.chars().filter(|ch| ch.is_alphabetic()).collect::<Vec<_>>();
    letters.len() >= 2 && letters.iter().all(|ch| ch.is_uppercase())
}

fn expanded_surface_starts_uppercase(value: &str) -> bool {
    value.chars().find(|ch| ch.is_alphabetic()).is_some_and(char::is_uppercase)
}

fn expanded_word_is_sentence_initial(ctx: &DetectorContext<'_>, token: &Token<'_>) -> bool {
    let prefix = ctx.text[..token.span.start].trim_end_matches(char::is_whitespace);
    prefix.is_empty()
        || prefix
            .chars()
            .next_back()
            .is_some_and(|ch| matches!(ch, '.' | '!' | '?' | '…'))
}

fn expanded_preposed_context_is_blocked(
    ctx: &DetectorContext<'_>,
    span: Span,
    head_span: Span,
) -> bool {
    if ctx.analysis.span_overlaps_grammar_opaque(span)
        || word_before_span_is_numeral(ctx.tokens(), span, ctx.morph)
        || token_is_proven_predicate_in_agreement_graph(ctx, head_span)
    {
        return true;
    }
    ctx.text[..span.start]
        .trim_end_matches([' ', '\t'])
        .chars()
        .next_back()
        .is_some_and(|ch| matches!(ch, ',' | ';' | ':' | '—' | '–'))
}

fn expanded_existing_modifier_edge_owns_pair(
    ctx: &DetectorContext<'_>,
    modifier_span: Span,
    head_span: Span,
) -> bool {
    ctx.fact_store().agreement_graph().edges().iter().any(|edge| {
        edge.kind == AgreementGraphEdgeKind::ModifierHead
            && edge.left.token.span == modifier_span
            && edge.right.token.span == head_span
            && edge.confidence.is_actionable()
            && edge.blockers.is_empty()
    })
}

fn expanded_confident_postposed_gap(
    ctx: &DetectorContext<'_>,
    head_span: Span,
    modifier_span: Span,
) -> bool {
    let between = &ctx.text[head_span.end..modifier_span.start];
    if between.contains(['\n', '\r'])
        || between.chars().filter(|ch| !ch.is_whitespace()).collect::<String>() != ","
    {
        return false;
    }
    ctx.text[modifier_span.end..]
        .chars()
        .find(|ch| !ch.is_whitespace())
        .is_some_and(|ch| ch == ',')
}

fn expanded_synthetic_modifier_edge<'a>(
    ctx: &DetectorContext<'a>,
    modifier_index: usize,
    head_index: usize,
    modifier_analyses: &[crate::morph::MorphAnalysis],
    head_analyses: &[crate::morph::MorphAnalysis],
    span: Span,
) -> crate::syntax::AgreementGraphEdge<'a> {
    let check = crate::morph::adj_noun_agreement_check(&modifier_analyses[0], &head_analyses[0]);
    crate::syntax::AgreementGraphEdge {
        kind: AgreementGraphEdgeKind::ModifierHead,
        left: crate::syntax::MorphosyntacticTerm {
            token_index: crate::analysis::TokenIndex::new(modifier_index),
            token: ctx.tokens()[modifier_index].clone(),
            role: crate::syntax::MorphosyntacticRole::Modifier,
            analyses: modifier_analyses.to_vec(),
        },
        right: crate::syntax::MorphosyntacticTerm {
            token_index: crate::analysis::TokenIndex::new(head_index),
            token: ctx.tokens()[head_index].clone(),
            role: crate::syntax::MorphosyntacticRole::Head,
            analyses: head_analyses.to_vec(),
        },
        span,
        constraint: crate::syntax::MorphosyntacticConstraint::Agreement(check),
        confidence: crate::syntax::SyntaxConfidence::Strong,
        blockers: Vec::new(),
    }
}

/// A relative pronoun already occupying a clause slot is not an
/// attributive modifier of the noun that starts the clause body.
fn relative_pronoun_owns_clause_slot(
    ctx: &DetectorContext<'_>,
    index: usize,
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    if analyses.is_empty()
        || !analyses.iter().all(|a| {
            a.lemma.len() == "который".len() && lower_ru(&a.lemma) == "который"
        })
    {
        return false;
    }
    if ctx.fact_store().relative_clauses().iter().any(|clause| {
        clause.is_actionable() && clause.relative_pronoun.token_index.get() == index
    }) {
        return true;
    }
    // In "отчёт о которой инженер проверил", the preposition owns
    // the relative. Leave any actual modifier of the subject untouched.
    if ctx.fact_store().nested_prepositional_relative(index).is_some() {
        return true;
    }
    // Clause ownership needs the role witness, not a unique antecedent.
    // A competing modifier edge must not erase the genitive reading.
    let comma = ctx.fact_store().fronted_relative_witness(index)
        .map(|witness| witness.comma_index)
        .or_else(|| sparse_fronted_relative_comma(ctx, index));
    if let Some(comma) = comma
        && let Some(head) = crate::syntax::previous_non_space_token(ctx.tokens(), comma)
        && !ctx.text[ctx.tokens()[head].span.end..ctx.tokens()[comma].span.start]
            .contains(['\n', '\r'])
        && ctx.analysis.raw_surface_readings(ctx.tokens()[head].text)
            .iter()
            .any(|a| a.pos == PartOfSpeech::Noun)
        && !ctx.analysis.span_overlaps_grammar_opaque(Span::new(
            ctx.tokens()[head].span.start,
            ctx.tokens()[index].span.end,
        ))
    {
        return true;
    }
    // A comma plus a case-licensing preposition is also a bounded
    // structural cue when the complete relative clause is unresolved.
    let Some(preposition) = crate::syntax::previous_non_space_token(ctx.tokens(), index) else {
        return false;
    };
    if !expanded_plain_gap(ctx.tokens(), preposition, index) {
        return false;
    }
    let Some(boundary) = crate::syntax::previous_non_space_token(ctx.tokens(), preposition) else {
        return false;
    };
    ctx.tokens()[boundary].kind == TokenKind::Punctuation
        && ctx.tokens()[boundary].text == ","
        && !ctx.text[ctx.tokens()[boundary].span.end..ctx.tokens()[preposition].span.start].contains(['\n', '\r'])
        && crate::syntax::syntax_preposition_government_is_compatible(ctx.tokens()[preposition].text, analyses)
}
