fn quantified_indeclinable_subject_predicate_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut out = Vec::new();
    for candidate in numeral_governed_nominal_group_candidates(tokens, 0) {
        if !candidate.is_actionable() {
            continue;
        }
        let numeral_readings = crate::morph::prefer_project_analyses(
            analyses_for_token(candidate.governor_token.get()),
        );
        let Some(group_number) = semantic_number_for_quantifier_readings(&numeral_readings) else {
            continue;
        };
        let head_index = candidate.group.head.token_index.get();
        let head_readings = crate::morph::prefer_project_analyses(analyses_for_token(head_index));
        if !quantity_head_readings_are_indeclinable(&head_readings) {
            continue;
        }
        let subject_readings = head_readings
            .into_iter()
            .filter(|analysis| {
                analysis.features.case == Some(crate::morph::Case::Nominative)
                    && analysis.features.number == Some(group_number)
            })
            .collect::<Vec<_>>();
        if subject_readings.is_empty() {
            continue;
        }

        let gap_index = candidate.group.end_token().saturating_add(1);
        let predicate_index = candidate.group.end_token().saturating_add(2);
        let (Some(gap), Some(predicate)) = (tokens.get(gap_index), tokens.get(predicate_index)) else {
            continue;
        };
        if gap.kind != TokenKind::Whitespace || predicate.kind != TokenKind::Word {
            continue;
        }
        let gap_blockers = whitespace_blockers(gap.text);
        let blockers = merge_blockers(candidate.blockers.clone(), gap_blockers);
        let predicate_readings = project_predicate_analyses(analyses_for_token(predicate_index))
            .into_iter()
            .filter(short_predicate_is_safe_for_quantified_subject)
            .collect::<Vec<_>>();
        if predicate_readings.is_empty() {
            continue;
        }

        let constraint = MorphosyntacticConstraint::Agreement(agreement_check_for_analyses(
            crate::morph::AgreementRelationKind::SubjectPredicate,
            &subject_readings,
            &predicate_readings,
        ));
        out.push(morphosyntactic_relation(
            MorphosyntacticRelationKind::QuantifiedSubjectPredicateAgreement,
            MorphosyntacticRole::Subject,
            head_index,
            candidate.group.head.token.clone(),
            subject_readings,
            MorphosyntacticRole::Predicate,
            predicate_index,
            predicate.clone(),
            predicate_readings,
            Span::new(candidate.governor.span.start, predicate.span.end),
            candidate.confidence.min(confidence_from_blockers(&blockers)),
            blockers,
            constraint,
        ));
    }
    out
}

fn short_predicate_is_safe_for_quantified_subject(
    analysis: &crate::morph::MorphAnalysis,
) -> bool {
    matches!(
        analysis.pos,
        crate::morph::PartOfSpeech::Adjective | crate::morph::PartOfSpeech::Participle
    ) && analysis.features.adjective_form == Some(crate::morph::AdjectiveForm::Short)
        && analysis.supports_subject_predicate_agreement()
}

fn quantity_head_readings_are_indeclinable(
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Noun
                && analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::Indeclinable)
        })
}

fn semantic_number_for_quantifier_readings(
    analyses: &[crate::morph::MorphAnalysis],
) -> Option<crate::morph::Number> {
    if analyses.is_empty()
        || analyses
            .iter()
            .any(|analysis| analysis.pos != crate::morph::PartOfSpeech::Numeral)
    {
        return None;
    }
    let mut numbers = analyses.iter().map(|analysis| {
        match crate::morph::numeral_government_class(analysis) {
            crate::morph::NumeralGovernmentClass::One => Some(crate::morph::Number::Singular),
            crate::morph::NumeralGovernmentClass::Paucal
            | crate::morph::NumeralGovernmentClass::Many
            | crate::morph::NumeralGovernmentClass::Collective => {
                Some(crate::morph::Number::Plural)
            }
            crate::morph::NumeralGovernmentClass::Ordinal
            | crate::morph::NumeralGovernmentClass::Unknown => None,
        }
    });
    let first = numbers.next()??;
    numbers.all(|number| number == Some(first)).then_some(first)
}

// A numeric measurement can be the complement of an instrumental
// dimension noun ("объёмом 2 ТБ"). Its unit is not a standalone subject.
// Do not apply this exclusion to an ordinary numeric subject ("2 ТБ осталось").
fn subject_is_instrumental_measurement_tail(
    tokens: &[Token<'_>],
    subject_index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    use crate::morph::{Case, PartOfSpeech};
    if !matches!(lower_ru(tokens[subject_index].text).as_str(),
        "кб" | "мб" | "гб" | "тб" | "пб" | "киб" | "миб" | "гиб" | "тиб" | "пиб")
    {
        return false;
    }
    let Some(number) = previous_non_space_token(tokens, subject_index) else {
        return false;
    };
    if tokens[number].kind != TokenKind::Number
        || !only_whitespace_between(tokens, number, subject_index)
        || !gap_blockers_after(tokens, number).is_empty()
    {
        return false;
    }
    let Some(dimension) = previous_adjacent_word_index(tokens, number) else {
        return false;
    };
    if !gap_blockers_after(tokens, dimension).is_empty() {
        return false;
    }
    let readings = crate::morph::prefer_project_analyses(analyses_for_token(dimension));
    !readings.is_empty() && readings.iter().all(|a| {
        a.pos == PartOfSpeech::Noun
            && a.features.case == Some(Case::Instrumental)
            && matches!(lower_ru(&a.lemma).as_str(), "объём" | "объем" | "размер" | "ёмкость" | "емкость")
    })
}
