pub(crate) fn readings_prove_nominative_subject(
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
    if is_coordination_conjunction(token.text) {
        return Vec::new();
    }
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

fn project_finite_copula_over_byl_noun_homonym(
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    let analyses = crate::morph::prefer_project_analyses(analyses);
    if analyses.is_empty() {
        return analyses;
    }
    let finite_copula = analyses
        .iter()
        .filter(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Verb
                && lower_ru(&analysis.lemma) == "быть"
                && analysis.supports_subject_predicate_agreement()
                && analysis.features.mood != Some(crate::morph::Mood::Imperative)
        })
        .cloned()
        .collect::<Vec<_>>();
    if finite_copula.is_empty() {
        return analyses;
    }
    let only_copula_or_byl_noun = analyses.iter().all(|analysis| {
        (analysis.pos == crate::morph::PartOfSpeech::Verb
            && lower_ru(&analysis.lemma) == "быть"
            && analysis.supports_subject_predicate_agreement())
            || (analysis.pos == crate::morph::PartOfSpeech::Noun
                && lower_ru(&analysis.lemma) == "быль")
    });
    if only_copula_or_byl_noun {
        finite_copula
    } else {
        analyses
    }
}

fn project_predicate_readings_for_explicit_pronoun_subject(
    subject_analyses: &[crate::morph::MorphAnalysis],
    predicate_analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    let predicate_analyses = crate::morph::prefer_project_analyses(predicate_analyses);
    let mut persons = subject_analyses
        .iter()
        .filter(|analysis| analysis.pos == crate::morph::PartOfSpeech::Pronoun)
        .filter_map(|analysis| analysis.features.person);
    let Some(person) = persons.next() else {
        return predicate_analyses;
    };
    if persons.any(|other| other != person) || person == crate::morph::Person::Second {
        return predicate_analyses;
    }
    if subject_analyses
        .iter()
        .any(|analysis| analysis.pos != crate::morph::PartOfSpeech::Pronoun)
    {
        return predicate_analyses;
    }
    let narrowed = predicate_analyses
        .iter()
        .filter(|analysis| analysis.features.mood != Some(crate::morph::Mood::Imperative))
        .cloned()
        .collect::<Vec<_>>();
    if narrowed.is_empty() { predicate_analyses } else { narrowed }
}

/// A bare nominative noun cannot be the object of an imperative. Require
/// every subject reading to be nominal, and at least one agreeing indicative
/// reading, before projecting the competing imperative out of this relation.
/// Keep the original ambiguity model: other contexts may license the command.
fn project_predicate_readings_for_explicit_nominal_subject(
    subject_analyses: &[crate::morph::MorphAnalysis],
    predicate_analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    use crate::morph::{Case, Mood, PartOfSpeech};
    if subject_analyses.is_empty()
        || !subject_analyses.iter().all(|a| {
            a.pos == PartOfSpeech::Noun && a.features.case == Some(Case::Nominative)
        })
        || !predicate_analyses.iter().any(|a| a.features.mood == Some(Mood::Imperative))
        || !predicate_analyses.iter().all(|a| {
            a.pos == PartOfSpeech::Verb && a.supports_subject_predicate_agreement()
                && matches!(a.features.mood, Some(Mood::Indicative | Mood::Imperative))
        })
        || !subject_analyses.iter().any(|subject| {
            predicate_analyses.iter().any(|predicate| {
                predicate.features.mood == Some(Mood::Indicative)
                    && subject_predicate_pair_is_compatible(subject, predicate)
            })
        })
    {
        return predicate_analyses;
    }
    predicate_analyses.into_iter()
        .filter(|a| a.features.mood != Some(Mood::Imperative))
        .collect()
}

fn contextual_subject_projection_is_safe(
    tokens: &[Token<'_>],
    subject_index: usize,
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    let nominal = analyses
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
    let has_accusative = nominal
        .iter()
        .any(|analysis| analysis.features.case == Some(crate::morph::Case::Accusative));
    if !has_accusative {
        return true;
    }

    let token = &tokens[subject_index];
    if !token.text.chars().next().is_some_and(char::is_uppercase) {
        return false;
    }
    nominal.iter().any(|analysis| {
        analysis.features.case == Some(crate::morph::Case::Nominative)
            && analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::ProperName)
            && !nominal.iter().any(|other| {
                other.lemma == analysis.lemma
                    && other.features.case == Some(crate::morph::Case::Accusative)
                    && other
                        .features
                        .grammemes
                        .contains(&crate::morph::Grammeme::ProperName)
            })
    })
}

fn predicate_allows_contextual_subject_projection(
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            !matches!(
                analysis.features.person,
                Some(crate::morph::Person::First | crate::morph::Person::Second)
            )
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

fn subject_follows_initial_da_i_prefix(
    tokens: &[Token<'_>],
    conjunction_index: usize,
    subject_index: usize,
) -> bool {
    if lower_ru(tokens[conjunction_index].text) != "и"
        || !only_whitespace_between(tokens, conjunction_index, subject_index)
    {
        return false;
    }
    let Some(prefix_index) = previous_word_token(tokens, conjunction_index) else {
        return false;
    };
    lower_ru(tokens[prefix_index].text) == "да"
        && only_whitespace_between(tokens, prefix_index, conjunction_index)
        && is_sentence_initial(tokens, prefix_index)
}
