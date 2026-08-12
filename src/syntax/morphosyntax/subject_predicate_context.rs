fn subject_is_head_of_prepositional_nominal_group(
    tokens: &[Token<'_>],
    subject_index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let Some(modifier_index) = previous_word_token(tokens, subject_index) else {
        return false;
    };
    if !only_whitespace_between(tokens, modifier_index, subject_index) {
        return false;
    }
    let Some(group) = nominal_group_from_start(tokens, modifier_index, 1) else {
        return false;
    };
    if group.head.token_index.get() != subject_index
        || resolve_nominal_group_roles(group, analyses_for_token).is_none()
    {
        return false;
    }
    let Some(preposition_index) = previous_word_token(tokens, modifier_index) else {
        return false;
    };
    only_whitespace_between(tokens, preposition_index, modifier_index)
        && crate::morph::is_known_russian_preposition(tokens[preposition_index].text)
}
