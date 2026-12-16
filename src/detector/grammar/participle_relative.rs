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
        |ctx, edge| !postpositive_participle_agrees_with_coordination_group(ctx, edge),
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
        |ctx, edge| !relative_pronoun_agrees_with_coordination_group(ctx, edge),
    )?;
    let owned = ctx.fact_store().agreement_graph().edges().iter()
        .filter(|edge| edge.kind == AgreementGraphEdgeKind::RelativePronounAntecedent)
        .map(|edge| edge.left.token_index.get())
        .collect::<BTreeSet<_>>();
    for index in 0..ctx.tokens().len() {
        if owned.contains(&index) {
            continue;
        }
        let Some((span, proof)) = crate::syntax::local_prepositional_relative_alternatives_conflict(
            ctx.tokens(), ctx.fact_store().ambiguity(), index,
        ) else {
            continue;
        };
        if ctx.analysis.span_overlaps_grammar_opaque(span) {
            continue;
        }
        // Every bounded antecedent conflicts, but their intended referent
        // is not unique. Report the error without a speculative repair.
        let mut issue = mk_issue(rule, ctx, span, message.to_owned(), None);
        issue.proof = Some(proof);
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
    let tokens = ctx.tokens();
    let basic_relative_spans = ctx
        .fact_store()
        .agreement_graph()
        .edges()
        .iter()
        .filter(|edge| edge.kind == AgreementGraphEdgeKind::RelativePronounAntecedent)
        .map(|edge| (edge.left.token.span.start, edge.left.token.span.end))
        .collect::<BTreeSet<_>>();
    let mut out = Vec::new();
    let mut reported = BTreeSet::new();

    for relative_index in 0..tokens.len() {
        let relative_token = &tokens[relative_index];
        if relative_token.kind != TokenKind::Word
            || basic_relative_spans.contains(&(relative_token.span.start, relative_token.span.end))
        {
            continue;
        }
        let relative_analyses = ctx
            .morph
            .analyze(relative_token.text)
            .into_iter()
            .filter(|analysis| analysis.lemma == "который" && analysis.pos.can_modify_noun())
            .collect::<Vec<_>>();
        if relative_analyses.is_empty()
            || !relative_analyses
                .iter()
                .any(|analysis| analysis.features.case == Some(crate::morph::Case::Genitive))
        {
            continue;
        }
        let Some(comma_index) = expanded_relative_fronting_comma(ctx, relative_index) else {
            continue;
        };
        if !expanded_relative_fronted_nominal_is_proven(ctx, comma_index, relative_index)
            || !expanded_relative_has_clause_body_after(ctx, relative_index)
        {
            continue;
        }
        let Some((antecedent_index, antecedent_analyses)) =
            expanded_relative_antecedent_before(ctx, comma_index)
        else {
            continue;
        };
        let span = Span::new(tokens[antecedent_index].span.start, relative_token.span.end);
        if ctx.analysis.span_overlaps_grammar_opaque(span) {
            continue;
        }
        let constraint = crate::syntax::MorphosyntacticConstraint::Agreement(
            crate::morph::feature_unification_agreement_check(
                crate::morph::AgreementRelationKind::RelativePronounAntecedent,
                &antecedent_analyses,
                &relative_analyses,
            ),
        );
        let edge = crate::syntax::AgreementGraphEdge {
            kind: AgreementGraphEdgeKind::RelativePronounAntecedent,
            left: crate::syntax::MorphosyntacticTerm {
                token_index: crate::analysis::TokenIndex::new(relative_index),
                token: relative_token.clone(),
                role: crate::syntax::MorphosyntacticRole::RelativePronoun,
                analyses: relative_analyses,
            },
            right: crate::syntax::MorphosyntacticTerm {
                token_index: crate::analysis::TokenIndex::new(antecedent_index),
                token: tokens[antecedent_index].clone(),
                role: crate::syntax::MorphosyntacticRole::Antecedent,
                analyses: antecedent_analyses,
            },
            span,
            constraint,
            confidence: crate::syntax::SyntaxConfidence::Strong,
            blockers: Vec::new(),
        };
        if !edge.is_conflict()
            || !reported.insert((edge.left.token.span.start, edge.left.token.span.end))
        {
            continue;
        }
        let mut issue = mk_issue(rule, ctx, edge.span, message.to_owned(), None);
        issue.proof = Some(agreement_edge_proof(&edge));
        issue.replacement = relative_pronoun_antecedent_replacement(ctx, &edge);
        out.push(issue);
    }

    Ok(out)
}

fn expanded_relative_fronting_comma(
    ctx: &DetectorContext<'_>,
    relative_index: usize,
) -> Option<usize> {
    let tokens = ctx.tokens();
    let mut words = 0usize;
    for index in (0..relative_index).rev() {
        let token = &tokens[index];
        if token.kind == TokenKind::Whitespace {
            if token.text.contains(['\n', '\r']) {
                return None;
            }
            continue;
        }
        if token.kind == TokenKind::Punctuation {
            return (token.text == "," && (1..=4).contains(&words)).then_some(index);
        }
        if token.kind != TokenKind::Word {
            return None;
        }
        if words == 0
            && (crate::morph::is_known_russian_preposition(token.text)
                || ctx
                    .morph
                    .analyze(token.text)
                    .iter()
                    .any(|analysis| analysis.pos == PartOfSpeech::Preposition))
        {
            return None;
        }
        words += 1;
        if words > 4 {
            return None;
        }
    }
    None
}

fn expanded_relative_fronted_nominal_is_proven(
    ctx: &DetectorContext<'_>,
    comma_index: usize,
    relative_index: usize,
) -> bool {
    let mut words = 0usize;
    let mut nominal_evidence = false;
    for token in &ctx.tokens()[comma_index + 1..relative_index] {
        if token.kind == TokenKind::Whitespace {
            if token.text.contains(['\n', '\r']) {
                return false;
            }
            continue;
        }
        if token.kind != TokenKind::Word {
            return false;
        }
        words += 1;
        if words > 3 {
            return false;
        }
        let analyses = ctx.analysis.raw_surface_readings(token.text).into_owned();
        if analyses.is_empty() {
            if !expanded_relative_unknown_cyrillic_word(token.text) {
                return false;
            }
            nominal_evidence = true;
            continue;
        }
        if analyses
            .iter()
            .any(|analysis| analysis.pos == PartOfSpeech::Noun)
        {
            nominal_evidence = true;
            continue;
        }
        if !analyses
            .iter()
            .any(|analysis| analysis.pos.can_modify_noun() || analysis.pos == PartOfSpeech::Numeral)
        {
            return false;
        }
    }
    words > 0 && nominal_evidence
}

fn expanded_relative_unknown_cyrillic_word(text: &str) -> bool {
    has_cyrillic(text)
        && !has_latin(text)
        && text
            .chars()
            .all(|ch| ch.is_alphabetic() || ch == 'ё' || ch == 'Ё')
}

fn expanded_relative_antecedent_before(
    ctx: &DetectorContext<'_>,
    comma_index: usize,
) -> Option<(usize, Vec<crate::morph::MorphAnalysis>)> {
    let tokens = ctx.tokens();
    if let Some(resolved) =
        crate::syntax::resolve_fronted_relative_antecedent_before(tokens, comma_index, &|index| {
            ctx.morph.analyze(tokens[index].text)
        })
    {
        return Some(resolved);
    }
    expanded_relative_surface_plural_antecedent_before(ctx, comma_index)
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

fn expanded_relative_has_clause_body_after(
    ctx: &DetectorContext<'_>,
    relative_index: usize,
) -> bool {
    let mut words = 0usize;
    let mut unknown_cyrillic = false;
    for token in &ctx.tokens()[relative_index + 1..] {
        if token.kind == TokenKind::Whitespace {
            if token.text.contains(['\n', '\r']) {
                return false;
            }
            continue;
        }
        if token.kind == TokenKind::Punctuation {
            return words > 0 && unknown_cyrillic && matches!(token.text, "," | "." | ";" | ":");
        }
        if token.kind != TokenKind::Word {
            return false;
        }
        words += 1;
        if words > 6 {
            return false;
        }
        let analyses = ctx.analysis.raw_surface_readings(token.text).into_owned();
        if analyses
            .iter()
            .any(|analysis| analysis.pos == PartOfSpeech::Verb)
        {
            return true;
        }
        if analyses.is_empty() {
            if !expanded_relative_unknown_cyrillic_word(token.text) {
                return false;
            }
            unknown_cyrillic = true;
        }
    }
    false
}
