fn infer_shared_subject<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    conjunction_index: usize,
    left_subject: Option<&MorphosyntacticTerm<'a>>,
    right_subject: Option<&MorphosyntacticTerm<'a>>,
    right: &PredicateCore<'a>,
) -> Option<MorphosyntacticTerm<'a>> {
    let left_subject = left_subject?;
    if right_subject.is_some_and(|subject| subject.token_index != left_subject.token_index) {
        return None;
    }
    if right_subject.is_some_and(|subject| subject.token_index == left_subject.token_index) {
        return Some(left_subject.clone());
    }
    if ((conjunction_index + 1)..right.predicate.token_index.get()).any(|index| {
        tokens[index].kind == TokenKind::Word
            && readings_may_be_nominative_subject(
                ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index)),
            )
    }) {
        return None;
    }
    coordination_subject_predicate_pair_is_compatible(&left_subject.analyses, &right.predicate.analyses)
        .then(|| left_subject.clone())
}

fn local_preposed_subject<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    lower_bound: usize,
    predicate: &PredicateCore<'a>,
) -> Option<MorphosyntacticTerm<'a>> {
    let predicate_index = predicate.predicate.token_index.get();
    let mut words_seen = 0usize;
    for index in (lower_bound..predicate_index).rev() {
        let token = &tokens[index];
        if token.kind == TokenKind::Punctuation
            && matches!(token.text, ";" | ":" | "—" | "–")
        {
            break;
        }
        if token.kind != TokenKind::Word {
            continue;
        }
        words_seen += 1;
        if words_seen > 4 {
            break;
        }
        if is_coordination_conjunction(token.text)
            || (token.text.chars().count() == 1
                && crate::morph::is_known_russian_preposition(token.text))
        {
            // The dictionary can represent a single-letter preposition as
            // an indeclinable personal initial. That reading is insufficient
            // evidence for a fallback subject in running prose.
            continue;
        }
        let analyses = ambiguity
            .analyses_for_token(crate::analysis::TokenIndex::new(index))
            .to_vec();
        if readings_prove_nominative_subject(&analyses, &predicate.predicate.analyses)
            && coordination_subject_predicate_pair_is_compatible(
                &analyses,
                &predicate.predicate.analyses,
            )
        {
            return Some(MorphosyntacticTerm {
                token_index: crate::analysis::TokenIndex::new(index),
                token: token.clone(),
                role: MorphosyntacticRole::Subject,
                analyses,
            });
        }
    }
    None
}

fn readings_may_be_nominative_subject(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    analyses.iter().any(|analysis| {
        matches!(
            analysis.pos,
            crate::morph::PartOfSpeech::Noun
                | crate::morph::PartOfSpeech::Pronoun
                | crate::morph::PartOfSpeech::Numeral
        ) && analysis.features.case == Some(crate::morph::Case::Nominative)
    })
}

fn coordination_subject_predicate_pair_is_compatible(
    subjects: &[crate::morph::MorphAnalysis],
    predicates: &[crate::morph::MorphAnalysis],
) -> bool {
    subjects.iter().any(|subject| {
        subject.features.case == Some(crate::morph::Case::Nominative)
            && predicates.iter().any(|predicate| {
                crate::morph::subject_predicate_compatibility(subject, predicate)
                    != crate::morph::MorphCompatibility::Incompatible
            })
    })
}

fn is_clause_coordination_conjunction(value: &str) -> bool {
    matches!(lower_ru(value).as_str(), "и" | "или" | "либо" | "а" | "но" | "зато")
}
