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

/// The nominal projection of a token is not necessarily its role in a chat.
/// Reject only the spurious subject edge, not a competing real subject.
fn chat_subject_has_competing_role(
    ctx: &DetectorContext<'_>,
    edge: &crate::syntax::AgreementGraphEdge<'_>,
) -> bool {
    use crate::morph::{Case, MorphCompatibility, subject_predicate_agreement_check};

    let word = edge.left.token.text;
    if !ctx.analysis.chat_guards || !matches!(word, "ли" | "ЛИ" | "это" | "ЭТО" | "куда") {
        return false;
    }
    let index = edge.left.token_index.get();
    let Some(mut previous) = expanded_previous_plain_word(ctx.tokens(), index) else {
        return false;
    };
    if matches!(word, "ли" | "ЛИ") {
        // In addition to a conjunction, OpenCorpora has the name Ли. Don't
        // turn «вряд ли буду» into «вряд ли будет», or blacklist the name.
        return matches!(lower_ru(previous.text).as_str(), "вряд" | "навряд" | "едва");
    }

    if word == "куда" {
        use crate::morph::Person;
        // In «ты куда пропал?» the admissible adverb is not the
        // proper-name homograph Куда. A first/second-person pronoun
        // fixes number and person, but does not fix past-tense gender.
        return edge.left.token_index < edge.right.token_index
            && ctx.analysis.raw_surface_readings(word).iter().any(|a| a.pos == PartOfSpeech::Adverb)
            && ctx.analysis.raw_surface_readings(previous.text).iter().any(|a| {
                let person = a.features.person;
                a.pos == PartOfSpeech::Pronoun
                    && a.features.case == Some(Case::Nominative)
                    && matches!(person, Some(Person::First | Person::Second))
                    && a.features.number.is_some()
                    && edge.right.analyses.iter().any(|verb| {
                        verb.pos == PartOfSpeech::Verb
                            && a.features.number == verb.features.number
                            && verb.features.person.is_none_or(|p| Some(p) == person)
                    })
            });
    }

    // «Вы это [уже] видели?» has a personal subject compatible with the
    // predicate and an accusative object. The same applies to «вы уже это…».
    if edge.left.token_index >= edge.right.token_index
        || !ctx.analysis.raw_surface_readings(word).iter().any(|a| {
            matches!(a.pos, PartOfSpeech::Pronoun | PartOfSpeech::Adjective)
                && a.features.case == Some(Case::Accusative)
        })
    {
        return false;
    }
    if previous.text == "уже" {
        let Some(pronoun) = expanded_previous_plain_word(ctx.tokens(), index - 2) else {
            return false;
        };
        previous = pronoun;
    }
    ctx.analysis.raw_surface_readings(previous.text).iter().any(|a| {
        a.pos == PartOfSpeech::Pronoun
            && a.features.case == Some(Case::Nominative)
            && a.features.person.is_some()
            && edge.right.analyses.iter().any(|verb| {
                verb.pos == PartOfSpeech::Verb
                    && subject_predicate_agreement_check(a, verb).compatibility
                        == MorphCompatibility::Compatible
            })
    })
}
