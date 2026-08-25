fn direct_verb_expected_cases(
    tokens: &[Token<'_>],
    governor_index: usize,
    mut expected_cases: Vec<crate::morph::Case>,
) -> Vec<crate::morph::Case> {
    if expected_cases.contains(&crate::morph::Case::Accusative)
        && !expected_cases.contains(&crate::morph::Case::Genitive)
        && verb_is_immediately_negated(tokens, governor_index)
    {
        expected_cases.push(crate::morph::Case::Genitive);
        expected_cases.sort_unstable();
        expected_cases.dedup();
    }
    expected_cases
}

fn verb_is_immediately_negated(tokens: &[Token<'_>], governor_index: usize) -> bool {
    let Some(negation_index) = (0..governor_index)
        .rev()
        .find(|index| tokens[*index].kind != TokenKind::Whitespace)
    else {
        return false;
    };
    let negation = &tokens[negation_index];
    if negation.kind != TokenKind::Word || lower_ru(negation.text) != "не" {
        return false;
    }
    !tokens[negation_index + 1..governor_index]
        .iter()
        .any(|token| token.kind != TokenKind::Whitespace || token.text.contains(['\n', '\r']))
}
