fn postverbal_group_can_be_subject(
    group: &ResolvedNominalGroupCandidate<'_>,
    governor_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    if !readings_prove_predicate_role(governor_analyses) {
        return false;
    }
    if postverbal_quantified_group_can_be_subject(group, governor_analyses) {
        return true;
    }
    let subject_analyses = group
        .head()
        .analyses()
        .iter()
        .filter(|analysis| {
            is_subject_analysis(analysis)
                && analysis.features.case == Some(crate::morph::Case::Nominative)
        })
        .collect::<Vec<_>>();
    if subject_analyses.is_empty() {
        return false;
    }
    let predicate_analyses = governor_analyses
        .iter()
        .filter(|analysis| is_predicate_analysis(analysis))
        .collect::<Vec<_>>();
    let agrees_with_predicate = subject_analyses.iter().any(|subject| {
        predicate_analyses
            .iter()
            .any(|predicate| predicate_can_agree_with_postverbal_subject(subject, predicate))
    });
    if !agrees_with_predicate {
        return false;
    }

    group.modifiers().iter().all(|modifier_slot| {
        modifier_slot.analyses().iter().any(|modifier| {
            subject_analyses.iter().any(|subject| {
                crate::morph::adj_noun_agreement_check(modifier, subject).compatibility
                    == crate::morph::MorphCompatibility::Compatible
            })
        })
    })
}


fn postverbal_quantified_group_can_be_subject(
    group: &ResolvedNominalGroupCandidate<'_>,
    governor_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    let (surface, numeral_analyses) = if let Some(first_modifier) = group.modifiers().first() {
        (
            first_modifier.structural().token.text,
            first_modifier.analyses(),
        )
    } else {
        (group.head().structural().token.text, group.head().analyses())
    };
    let class = numeral_component_class_for_surface(surface);
    if !matches!(
        class,
        NumeralComponentClass::UnitPaucal
            | NumeralComponentClass::UnitMany
            | NumeralComponentClass::Collective
    ) || !numeral_analyses.iter().any(|analysis| {
        analysis.pos == crate::morph::PartOfSpeech::Numeral
            && analysis.features.case == Some(crate::morph::Case::Nominative)
    }) {
        return false;
    }
    if !governor_analyses.iter().any(|analysis| {
        is_predicate_analysis(analysis)
            && analysis.features.number == Some(crate::morph::Number::Plural)
    }) {
        return false;
    }
    if group.modifiers().is_empty() {
        return true;
    }

    let (expected_case, expected_number) = match lower_ru(surface).as_str() {
        "оба" | "обе" => (crate::morph::Case::Genitive, crate::morph::Number::Singular),
        _ if class == NumeralComponentClass::UnitPaucal => {
            (crate::morph::Case::Genitive, crate::morph::Number::Singular)
        }
        _ => (crate::morph::Case::Genitive, crate::morph::Number::Plural),
    };
    group.head().analyses().iter().any(|analysis| {
        analysis.features.case == Some(expected_case)
            && analysis.features.number == Some(expected_number)
    })
}

fn predicate_can_agree_with_postverbal_subject(
    subject: &crate::morph::MorphAnalysis,
    predicate: &crate::morph::MorphAnalysis,
) -> bool {
    if predicate.pos == crate::morph::PartOfSpeech::Adjective
        && predicate.features.adjective_form == Some(crate::morph::AdjectiveForm::Short)
    {
        return crate::morph::number_compatibility(
            subject.features.number,
            predicate.features.number,
        ) == crate::morph::MorphCompatibility::Compatible
            && crate::morph::gender_compatibility(
                subject.features.number,
                predicate.features.number,
                subject.features.gender,
                predicate.features.gender,
            ) == crate::morph::MorphCompatibility::Compatible;
    }

    crate::morph::subject_predicate_compatibility(subject, predicate)
        == crate::morph::MorphCompatibility::Compatible
}


fn preverbal_subject_is_already_plausible(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    governor_index: usize,
    governor_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    if !readings_prove_predicate_role(governor_analyses) || governor_index == 0 {
        return false;
    }
    let predicate_analyses = governor_analyses
        .iter()
        .filter(|analysis| is_predicate_analysis(analysis))
        .collect::<Vec<_>>();
    let mut inspected_words = 0usize;
    for index in (0..governor_index).rev() {
        let token = &tokens[index];
        if matches!(token.kind, TokenKind::Punctuation)
            && token.text.chars().any(|ch| matches!(ch, '.' | '!' | '?' | ';' | ':' | ','))
        {
            break;
        }
        if token.kind != TokenKind::Word {
            continue;
        }
        if matches!(lower_ru(token.text).as_str(), "и" | "или" | "либо" | "да") {
            continue;
        }
        inspected_words += 1;
        if inspected_words > 6 {
            break;
        }
        if token_is_locally_coordinated(tokens, index) {
            continue;
        }
        let analyses = ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index));
        if analyses.iter().filter(|analysis| {
            is_subject_analysis(analysis)
                && analysis.features.case == Some(crate::morph::Case::Nominative)
        }).any(|subject| {
            predicate_analyses.iter().any(|predicate| {
                predicate_can_agree_with_postverbal_subject(subject, predicate)
            })
        }) {
            return true;
        }
    }
    false
}


fn token_is_locally_coordinated(tokens: &[Token<'_>], index: usize) -> bool {
    let is_coord = |value: &str| {
        matches!(lower_ru(value).as_str(), "и" | "или" | "либо" | "да")
    };
    previous_word_token(tokens, index)
        .is_some_and(|neighbor| is_coord(tokens[neighbor].text))
        || next_word_token(tokens, index)
            .is_some_and(|neighbor| is_coord(tokens[neighbor].text))
}
