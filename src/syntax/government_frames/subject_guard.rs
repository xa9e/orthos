fn postverbal_group_can_be_subject(
    group: &ResolvedNominalGroupCandidate<'_>,
    governor_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    if !readings_prove_predicate_role(governor_analyses) {
        return false;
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
