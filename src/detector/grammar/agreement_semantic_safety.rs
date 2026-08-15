fn semantic_gender_predicate_is_allowed(edge: &crate::syntax::AgreementGraphEdge<'_>) -> bool {
    if edge.right.analyses.is_empty() {
        return false;
    }
    let predicate_genders = edge
        .right
        .analyses
        .iter()
        .filter(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Verb | crate::morph::PartOfSpeech::Participle
            ) && analysis.features.tense == Some(crate::morph::Tense::Past)
                && analysis.features.number == Some(crate::morph::Number::Singular)
        })
        .filter_map(|analysis| analysis.features.gender)
        .collect::<BTreeSet<_>>();
    let mut predicate_genders = predicate_genders.into_iter();
    let Some(predicate_gender) = predicate_genders.next() else {
        return false;
    };
    if predicate_genders.next().is_some() {
        return false;
    }

    edge.left.analyses.iter().any(|analysis| {
        crate::morph::subject_allows_semantic_gender_agreement(analysis, predicate_gender)
    })
}
