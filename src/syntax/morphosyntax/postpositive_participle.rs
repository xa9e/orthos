fn postpositive_participle_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut out = Vec::new();
    for comma_index in 0..tokens.len() {
        if tokens[comma_index].kind != TokenKind::Punctuation || tokens[comma_index].text != "," {
            continue;
        }
        let Some(participle_index) = next_non_whitespace_index(tokens, comma_index) else {
            continue;
        };
        if tokens[participle_index].kind != TokenKind::Word {
            continue;
        }
        if gap_has_newline(tokens, comma_index, participle_index) {
            continue;
        }

        let participle_analyses = project_full_participle_analyses(analyses_for_token(participle_index));
        if participle_analyses.is_empty() {
            continue;
        }
        let Some((head_index, head_analyses)) = resolve_participle_head_before(
            tokens,
            comma_index,
            &participle_analyses,
            analyses_for_token,
        ) else {
            continue;
        };
        if postpositive_participle_has_competing_head(
            tokens,
            participle_index,
            &participle_analyses,
            analyses_for_token,
        ) {
            continue;
        }

        let constraint = MorphosyntacticConstraint::Agreement(agreement_check_for_analyses(
            crate::morph::AgreementRelationKind::AdjectiveNoun,
            &participle_analyses,
            &head_analyses,
        ));
        out.push(morphosyntactic_relation(
            MorphosyntacticRelationKind::PostpositiveParticipleAgreement,
            MorphosyntacticRole::Modifier,
            participle_index,
            tokens[participle_index].clone(),
            participle_analyses,
            MorphosyntacticRole::Head,
            head_index,
            tokens[head_index].clone(),
            head_analyses,
            Span::new(tokens[head_index].span.start, tokens[participle_index].span.end),
            SyntaxConfidence::Strong,
            Vec::new(),
            constraint,
        ));
    }
    out
}

pub(crate) fn project_full_participle_analyses(
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    if analyses.is_empty()
        || analyses.iter().any(|analysis| {
            analysis.pos != crate::morph::PartOfSpeech::Participle
                || analysis.features.adjective_form != Some(crate::morph::AdjectiveForm::Full)
        })
    {
        return Vec::new();
    }
    analyses
}

fn postpositive_participle_has_competing_head(
    tokens: &[Token<'_>],
    participle_index: usize,
    participle_analyses: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let mut words = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(participle_index + 1) {
        if token.kind == TokenKind::Punctuation
            && token.text.chars().any(|ch| matches!(ch, ',' | ';' | '.' | '!' | '?' | ':' | '—'))
        {
            break;
        }
        if token.kind != TokenKind::Word {
            continue;
        }
        if is_coordination_conjunction(token.text) {
            continue;
        }
        words += 1;
        if words > 4 {
            break;
        }
        // A case-licensed preposition is not a competing nominal head,
        // even if the dictionary also treats its surface as a noun.
        if preposition_has_local_nominal_complement(tokens, index, analyses_for_token) {
            continue;
        }
        let analyses = analyses_for_token(index);
        if words == 1
            && analyses.is_empty()
            && token.text.chars().any(|ch| ch.is_ascii_alphabetic())
        {
            return true;
        }
        if attributive_modifier_agrees_with_nominal(participle_analyses, &analyses) {
            return true;
        }
    }
    false
}

fn previous_non_whitespace_index(tokens: &[Token<'_>], index: usize) -> Option<usize> {
    (0..index).rev().find(|candidate| tokens[*candidate].kind != TokenKind::Whitespace)
}

fn next_non_whitespace_index(tokens: &[Token<'_>], index: usize) -> Option<usize> {
    (index + 1..tokens.len()).find(|candidate| tokens[*candidate].kind != TokenKind::Whitespace)
}

fn gap_has_newline(tokens: &[Token<'_>], left: usize, right: usize) -> bool {
    tokens[left + 1..right]
        .iter()
        .any(|token| token.kind == TokenKind::Whitespace && token.text.contains(['\n', '\r']))
}
