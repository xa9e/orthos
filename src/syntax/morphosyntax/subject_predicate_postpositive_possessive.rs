fn postpositive_possessive_subject_predicate_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut out = Vec::new();
    for start in 0..tokens.len().saturating_sub(4) {
        let [subject, first_gap, possessive, second_gap, predicate] =
            &tokens[start..start + 5]
        else {
            continue;
        };
        if subject.kind != TokenKind::Word
            || first_gap.kind != TokenKind::Whitespace
            || possessive.kind != TokenKind::Word
            || second_gap.kind != TokenKind::Whitespace
            || predicate.kind != TokenKind::Word
            || !whitespace_blockers(first_gap.text).is_empty()
            || !whitespace_blockers(second_gap.text).is_empty()
        {
            continue;
        }

        let subject_index = start;
        let possessive_index = start + 2;
        let predicate_index = start + 4;
        let subject_readings = project_subject_analyses(
            subject,
            analyses_for_token(subject_index),
        );
        if !postpositive_possessive_readings_are_proven(
            &analyses_for_token(possessive_index),
        ) {
            continue;
        }
        let predicate_readings = proven_finite_predicate_readings(
            analyses_for_token(predicate_index),
            &subject_readings,
        );
        if predicate_readings.is_empty()
            || !readings_prove_nominative_subject(&subject_readings, &predicate_readings)
            || !subject_readings.iter().all(|analysis| {
                analysis.features.case == Some(crate::morph::Case::Nominative)
            })
            || !adjacent_subject_context_is_safe(
                tokens,
                subject_index,
                predicate_index,
                &subject_readings,
                analyses_for_token,
            )
        {
            continue;
        }

        let candidate = SyntaxRelationCandidate {
            kind: SyntaxRelationKind::SubjectPredicate,
            left: subject.clone(),
            right: predicate.clone(),
            span: Span::new(subject.span.start, predicate.span.end),
            confidence: SyntaxConfidence::Strong,
            blockers: Vec::new(),
        };
        if let Some(relation) = build_subject_predicate_relation(
            &candidate,
            subject_index,
            subject.clone(),
            subject_readings,
            predicate_index,
            predicate.clone(),
            predicate_readings,
        ) {
            out.push(relation);
        }
    }
    out
}

fn postpositive_possessive_readings_are_proven(
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    let analyses = crate::morph::prefer_project_analyses(analyses.to_vec());
    let is_fixed_possessive = |analysis: &crate::morph::MorphAnalysis| {
        analysis.pos == crate::morph::PartOfSpeech::Adjective
            && analysis.features.normalized_tags.contains("apro")
            && analysis.features.normalized_tags.contains("fixd")
    };
    let is_matching_personal_pronoun_homonym = |analysis: &crate::morph::MorphAnalysis| {
        analysis.pos == crate::morph::PartOfSpeech::Pronoun
            && analysis.features.normalized_tags.contains("3per")
            && matches!(
                analysis.features.case,
                Some(crate::morph::Case::Genitive | crate::morph::Case::Accusative)
            )
    };
    !analyses.is_empty()
        && analyses.iter().any(is_fixed_possessive)
        && analyses
            .iter()
            .all(|analysis| is_fixed_possessive(analysis) || is_matching_personal_pronoun_homonym(analysis))
}
