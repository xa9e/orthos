fn readings_prove_nominative_subject(
    analyses: &[crate::morph::MorphAnalysis],
    predicate_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    let subject_readings = analyses
        .iter()
        .filter(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Noun
                    | crate::morph::PartOfSpeech::Pronoun
                    | crate::morph::PartOfSpeech::Numeral
            )
        })
        .collect::<Vec<_>>();
    if subject_readings.is_empty() {
        return false;
    }
    if subject_readings
        .iter()
        .all(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative))
    {
        return true;
    }

    if subject_readings.iter().all(|analysis| {
        analysis.pos == crate::morph::PartOfSpeech::Noun
            && analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::Indeclinable)
    }) && let Some(predicate_number) = unambiguous_predicate_number(predicate_analyses)
        && subject_readings.iter().any(|analysis| {
            analysis.features.case == Some(crate::morph::Case::Nominative)
                && analysis.features.number == Some(predicate_number)
        })
    {
        return true;
    }

    let same_lemma = subject_readings
        .first()
        .is_some_and(|first| subject_readings.iter().all(|analysis| analysis.lemma == first.lemma));
    let inanimate_nom_acc_syncretism = same_lemma
        && subject_readings
            .iter()
            .all(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
        && subject_readings
            .iter()
            .any(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative))
        && subject_readings.iter().all(|analysis| match analysis.features.case {
            Some(crate::morph::Case::Nominative) => true,
            Some(crate::morph::Case::Accusative) => {
                analysis.features.animacy == Some(crate::morph::Animacy::Inanimate)
            }
            _ => false,
        });
    let predicate_supports_syncretic_subject = !predicate_analyses.is_empty()
        && predicate_analyses.iter().all(|analysis| {
            analysis.features.person.is_none()
                || analysis.features.person == Some(crate::morph::Person::Third)
        });
    inanimate_nom_acc_syncretism && predicate_supports_syncretic_subject
}

fn unambiguous_predicate_number(
    predicate_analyses: &[crate::morph::MorphAnalysis],
) -> Option<crate::morph::Number> {
    let mut numbers = predicate_analyses
        .iter()
        .filter_map(|analysis| analysis.features.number);
    let first = numbers.next()?;
    numbers.all(|number| number == first).then_some(first)
}

fn project_indeclinable_subject_analyses(
    analyses: Vec<crate::morph::MorphAnalysis>,
    predicate_analyses: &[crate::morph::MorphAnalysis],
) -> Vec<crate::morph::MorphAnalysis> {
    let analyses = crate::morph::prefer_project_analyses(analyses);
    if analyses.is_empty()
        || !analyses.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Noun
                && analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::Indeclinable)
        })
    {
        return analyses;
    }
    let Some(number) = unambiguous_predicate_number(predicate_analyses) else {
        return analyses;
    };
    let narrowed = analyses
        .iter()
        .filter(|analysis| {
            analysis.features.case == Some(crate::morph::Case::Nominative)
                && analysis.features.number == Some(number)
        })
        .cloned()
        .collect::<Vec<_>>();
    if narrowed.is_empty() { analyses } else { narrowed }
}

fn project_subject_analyses(
    token: &Token<'_>,
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    prefer_common_readings_for_lowercase(
        token,
        crate::morph::prefer_project_analyses(analyses)
            .into_iter()
            .filter(is_subject_analysis)
            .collect(),
    )
}

fn readings_prove_predicate_role(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            is_predicate_analysis(analysis)
                && analysis.features.mood != Some(crate::morph::Mood::Imperative)
        })
}

fn project_predicate_analyses(
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    crate::morph::prefer_project_analyses(analyses)
        .into_iter()
        .filter(is_predicate_analysis)
        .collect()
}
