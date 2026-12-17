fn postpositive_participle_agreement_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    agreement_graph_detector(
        rule,
        ctx,
        message,
        AgreementGraphEdgeKind::PostpositiveParticipleHead,
        |_, _| true,
    )
}

fn participle_agreement_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    agreement_graph_detector(
        rule,
        ctx,
        message,
        AgreementGraphEdgeKind::ModifierHead,
        expanded_participle_modifier_head_edge,
    )
}

fn relative_pronoun_antecedent_agreement_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut issues = agreement_graph_detector(
        rule,
        ctx,
        message,
        AgreementGraphEdgeKind::RelativePronounAntecedent,
        |_, _| true,
    )?;
    for conflict in ctx.fact_store().relative_alternative_conflicts() {
        // The fact proves disagreement, not which noun the author intended.
        let mut issue = mk_issue(rule, ctx, conflict.span, message.to_owned(), None);
        issue.proof = Some(conflict.diagnostic_proof());
        issues.push(issue);
    }
    Ok(issues)
}

fn expanded_participle_modifier_head_edge(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    // A typed postpositive-participle relation owns attachment to the noun before
    // the opening comma. Do not let the expanded forward-looking modifier edge
    // reinterpret the same participle as modifying a later nominative noun; that
    // creates a false agreement conflict and can overlap the closing-comma fix.
    if ctx.fact_store().agreement_graph().edges().iter().any(|candidate| {
        candidate.kind == AgreementGraphEdgeKind::PostpositiveParticipleHead
            && candidate.left.token.span == edge.left.token.span
    }) {
        return false;
    }
    let words = word_tokens_in_span(ctx.tokens(), edge.span);
    if words.len() < 3
        || words.first().is_none_or(|token| token.span != edge.left.token.span)
        || words.last().is_none_or(|token| token.span != edge.right.token.span)
    {
        return false;
    }
    if words.len() == 3
        && ctx
            .morph
            .analyze(words[1].text)
            .iter()
            .any(|analysis| analysis.pos.can_modify_noun())
    {
        // A bounded two-modifier nominal group is already owned by
        // nominal_group_modifier_agreement_basic; do not duplicate it here.
        return false;
    }
    !crate::syntax::project_full_participle_analyses(ctx.morph.analyze(edge.left.token.text))
        .is_empty()
}

fn relative_pronoun_antecedent_agreement_expanded_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    use crate::syntax::{DiagnosticFact, SuppressionReason};

    let facts = ctx.fact_store();
    let mut out = Vec::new();
    for word in facts.ambiguity().token_ambiguities() {
        if !word.analyses.iter().any(|a| {
            a.lemma == "который" && a.pos.can_modify_noun()
                && a.features.case == Some(crate::morph::Case::Genitive)
        }) {
            continue;
        }
        let index = word.token_index.get();
        let witness = facts.fronted_relative_witness(index);
        let (edge, evidence) = if let Some(witness) = witness
            && let Some(edge) = facts.fronted_relative_edge(&witness)
        {
            (edge, Some(witness))
        } else if let Some(edge) = sparse_fronted_relative_edge(ctx, index, witness) {
            (edge, None)
        } else {
            continue;
        };
        if !edge.is_conflict() {
            continue;
        }
        let Some(mut issue) = agreement_conflict_issue(rule, ctx, message, &edge) else {
            continue;
        };
        if let Some(witness) = evidence {
            let predicate = &ctx.tokens()[witness.predicate_index];
            issue.proof = issue.proof.map(|proof| {
                proof
                    .with_fact(DiagnosticFact::new(
                        "relative_role", "fronted_genitive", Some(word.token.span),
                    ))
                    .with_fact(DiagnosticFact::new(
                        "fronted_nominal_role", witness.front_role.as_str(),
                        Some(ctx.tokens()[witness.front_index].span),
                    ))
                    .with_fact(DiagnosticFact::new(
                        "relative_predicate", predicate.text, Some(predicate.span),
                    ))
            });
        } else {
            // Missing dictionary evidence can sustain the old warning,
            // never a choice of target case, inflection or automatic edit.
            issue.replacement = None;
            issue.proof = issue.proof.map(|proof| {
                proof
                    .with_fact(DiagnosticFact::new(
                        "relative_evidence", "sparse_lexicon", Some(edge.span),
                    ))
                    .with_blockers([SuppressionReason::UnknownMorphology])
            });
        }
        out.push(issue);
    }
    Ok(out)
}

fn sparse_fronted_relative_edge<'a>(
    ctx: &DetectorContext<'a>,
    index: usize,
    witness: Option<crate::syntax::FrontedRelativeWitness>,
) -> Option<crate::syntax::AgreementGraphEdge<'a>> {
    let head = if let Some(witness) = witness {
        // The known clause has no unique lexical head. Do not try a
        // second parse; only the legacy single unknown plural is eligible.
        expanded_relative_surface_plural_antecedent_before(ctx, witness.comma_index)?
    } else {
        let comma = sparse_fronted_relative_comma(ctx, index)?;
        crate::syntax::resolve_fronted_relative_antecedent_before(ctx.tokens(), comma, &|i| {
            ctx.analysis.analyses_for_token_index(crate::analysis::TokenIndex::new(i)).to_vec()
        })
        .or_else(|| expanded_relative_surface_plural_antecedent_before(ctx, comma))?
    };
    let relative = ctx.analysis.analyses_for_token_index(crate::analysis::TokenIndex::new(index))
        .iter()
        .filter(|a| a.lemma == "который" && a.pos.can_modify_noun())
        .cloned()
        .collect();
    ctx.fact_store().fronted_agreement_edge(index, head, relative)
}

/// Legacy sparse-lexicon fallback only. An unknown Cyrillic front or an
/// unknown predicate in a bounded phrase may preserve a warning; a rejected
/// parse of fully known words must not get a second chance here.
fn sparse_fronted_relative_comma(
    ctx: &DetectorContext<'_>,
    relative_index: usize,
) -> Option<usize> {
    let tokens = ctx.tokens();
    let readings = |i| ctx.analysis.analyses_for_token_index(crate::analysis::TokenIndex::new(i));
    if !readings(relative_index).iter().any(|a| {
        a.lemma == "который" && a.pos.can_modify_noun()
            && a.features.case == Some(crate::morph::Case::Genitive)
    }) {
        return None;
    }
    let mut words = 0;
    let mut nominal = false;
    let mut unknown_front = false;
    let mut comma = None;
    for index in (0..relative_index).rev() {
        let token = &tokens[index];
        match token.kind {
            TokenKind::Whitespace if !token.text.contains(['\n', '\r']) => continue,
            TokenKind::Punctuation if token.text == "," && nominal => {
                comma = Some(index);
                break;
            }
            TokenKind::Word if words < 3 => {}
            _ => return None,
        }
        let analyses = readings(index);
        if words == 0 && (crate::morph::is_known_russian_preposition(token.text)
            || analyses.iter().any(|a| a.pos == PartOfSpeech::Preposition))
        {
            return None;
        }
        words += 1;
        if analyses.is_empty() && expanded_relative_unknown_cyrillic_word(token.text) {
            nominal = true;
            unknown_front = true;
        } else if analyses.iter().any(|a| a.pos == PartOfSpeech::Noun) {
            nominal = true;
        } else if !analyses.iter().any(|a| a.pos.can_modify_noun() || a.pos == PartOfSpeech::Numeral) {
            return None;
        }
    }
    let comma = comma?;
    let mut body_words = 0;
    let mut unknown_body = false;
    for (index, token) in tokens.iter().enumerate().skip(relative_index + 1) {
        match token.kind {
            TokenKind::Whitespace if !token.text.contains(['\n', '\r']) => continue,
            TokenKind::Punctuation if matches!(token.text, "," | "." | ";" | ":") => {
                return unknown_body.then_some(comma);
            }
            TokenKind::Word if body_words < 6 => {}
            _ => return None,
        }
        body_words += 1;
        let analyses = readings(index);
        if analyses.iter().any(|a| a.pos == PartOfSpeech::Verb) {
            return unknown_front.then_some(comma);
        }
        if analyses.is_empty() {
            if !expanded_relative_unknown_cyrillic_word(token.text) {
                return None;
            }
            unknown_body = true;
        }
    }
    None
}

fn expanded_relative_unknown_cyrillic_word(text: &str) -> bool {
    has_cyrillic(text)
        && !has_latin(text)
        && text
            .chars()
            .all(|ch| ch.is_alphabetic() || ch == 'ё' || ch == 'Ё')
}

fn expanded_relative_surface_plural_antecedent_before(
    ctx: &DetectorContext<'_>,
    comma_index: usize,
) -> Option<(usize, Vec<crate::morph::MorphAnalysis>)> {
    let tokens = ctx.tokens();
    let mut word_index = None;
    for index in (0..comma_index).rev() {
        let token = &tokens[index];
        if token.kind == TokenKind::Whitespace {
            if token.text.contains(['\n', '\r']) {
                break;
            }
            continue;
        }
        if token.kind == TokenKind::Punctuation {
            if matches!(token.text, "." | "!" | "?" | ";" | ":") {
                break;
            }
            return None;
        }
        if token.kind != TokenKind::Word || word_index.replace(index).is_some() {
            return None;
        }
    }
    let index = word_index?;
    let token = &tokens[index];
    if !ctx.analysis.raw_surface_readings(token.text).is_empty()
        || !expanded_relative_unknown_cyrillic_word(token.text)
        || !expanded_relative_surface_proves_plural(ctx, token.text)
    {
        return None;
    }

    let features = crate::morph::MorphFeatures {
        number: Some(crate::morph::Number::Plural),
        ..Default::default()
    };
    let analysis = crate::morph::MorphAnalysis::new(
        token.text,
        lower_ru(token.text),
        PartOfSpeech::Noun,
        features,
    );
    Some((index, vec![analysis]))
}

fn expanded_relative_surface_proves_plural(ctx: &DetectorContext<'_>, text: &str) -> bool {
    let lower = lower_ru(text);
    if lower.chars().count() < 4 {
        return false;
    }
    if let Some(stem) = lower.strip_suffix('ы') {
        return stem.chars().count() >= 3;
    }
    let Some(stem) = lower.strip_suffix('и') else {
        return false;
    };
    [stem.to_owned(), format!("{stem}ь"), format!("{stem}й")]
        .into_iter()
        .any(|singular| {
            ctx.morph.analyze(&singular).iter().any(|analysis| {
                analysis.pos == PartOfSpeech::Noun
                    && analysis.features.number == Some(crate::morph::Number::Singular)
                    && analysis.features.case == Some(crate::morph::Case::Nominative)
            })
        })
}
