fn relative_pronoun_antecedent_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut out = Vec::new();
    for relative_index in 0..tokens.len() {
        if tokens[relative_index].kind != TokenKind::Word {
            continue;
        }
        let relative_analyses = project_relative_pronoun_analyses(analyses_for_token(relative_index));
        if relative_analyses.is_empty() {
            continue;
        }
        let Some((antecedent_index, separator_start)) = relative_antecedent_index(
            tokens,
            relative_index,
            &relative_analyses,
            analyses_for_token,
        )
        else {
            continue;
        };
        if tokens[antecedent_index].kind != TokenKind::Word
            || gap_has_newline(tokens, antecedent_index, relative_index)
        {
            continue;
        }
        let antecedent_analyses = project_relative_antecedent_analyses(analyses_for_token(antecedent_index));
        if antecedent_analyses.is_empty() {
            continue;
        }
        if separator_start > antecedent_index + 1
            && tokens[antecedent_index + 1..separator_start]
                .iter()
                .any(|token| token.kind == TokenKind::Punctuation && token.text != ",")
        {
            continue;
        }

        let constraint = MorphosyntacticConstraint::Agreement(agreement_check_for_analyses(
            crate::morph::AgreementRelationKind::RelativePronounAntecedent,
            &antecedent_analyses,
            &relative_analyses,
        ));
        out.push(morphosyntactic_relation(
            MorphosyntacticRelationKind::RelativePronounAntecedentAgreement,
            MorphosyntacticRole::Antecedent,
            antecedent_index,
            tokens[antecedent_index].clone(),
            antecedent_analyses,
            MorphosyntacticRole::RelativePronoun,
            relative_index,
            tokens[relative_index].clone(),
            relative_analyses,
            Span::new(tokens[antecedent_index].span.start, tokens[relative_index].span.end),
            SyntaxConfidence::Strong,
            Vec::new(),
            constraint,
        ));
    }
    out
}

fn project_relative_pronoun_analyses(
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    let projected = analyses
        .into_iter()
        .filter(|analysis| analysis.lemma == "который" && analysis.pos.can_modify_noun())
        .collect::<Vec<_>>();
    if projected.is_empty() {
        return Vec::new();
    }
    projected
}

fn project_relative_antecedent_analyses(
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    reliable_noun_analyses(analyses)
}

fn relative_antecedent_index(
    tokens: &[Token<'_>],
    relative_index: usize,
    relative_analyses: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Option<(usize, usize)> {
    let previous = previous_non_whitespace_index(tokens, relative_index)?;
    if tokens[previous].kind == TokenKind::Punctuation && tokens[previous].text == "," {
        let (index, _) = resolve_relative_head_before(
            tokens,
            previous,
            relative_analyses,
            analyses_for_token,
        )?;
        return Some((index, previous));
    }
    if tokens[previous].kind == TokenKind::Word
        && (crate::morph::is_known_russian_preposition(tokens[previous].text)
            || analyses_for_token(previous)
                .iter()
                .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Preposition))
    {
        let before_preposition = previous_non_whitespace_index(tokens, previous)?;
        if tokens[before_preposition].kind == TokenKind::Punctuation
            && tokens[before_preposition].text == ","
        {
            let (index, _) = resolve_relative_head_before(
                tokens,
                before_preposition,
                relative_analyses,
                analyses_for_token,
            )?;
            return Some((index, before_preposition));
        }
        if recent_comma_before(tokens, before_preposition, 4).is_some() {
            return None;
        }
        let analyses = reliable_noun_analyses(analyses_for_token(before_preposition));
        return (!analyses.is_empty()).then_some((before_preposition, previous));
    }
    if tokens[previous].kind != TokenKind::Word
        || recent_comma_before(tokens, previous, 4).is_some()
    {
        return None;
    }
    let analyses = reliable_noun_analyses(analyses_for_token(previous));
    (!analyses.is_empty()).then_some((previous, relative_index))
}
