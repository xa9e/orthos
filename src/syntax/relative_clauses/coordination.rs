fn predicate_belongs_to_followup_relative_branch(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    previous_relative_predicate: usize,
    candidate_predicate: usize,
) -> bool {
    let followup_relative = (previous_relative_predicate + 1..candidate_predicate)
        .rev()
        .find(|index| {
            tokens[*index].kind == TokenKind::Word
                && ambiguity
                    .analyses_for_token(crate::analysis::TokenIndex::new(*index))
                    .iter()
                    .any(is_relative_pronoun_reading)
        });
    let Some(relative_index) = followup_relative else {
        return false;
    };
    next_proven_predicate(tokens, ambiguity, relative_index, 10)
        .is_some_and(|(predicate_index, _)| predicate_index == candidate_predicate)
}
