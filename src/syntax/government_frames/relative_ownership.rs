/// A proven fronted direct object and a matching, separately established
/// postposed subject occupy different slots. Preserve the losing government
/// frame for explanation, but do not use it to "correct" the subject.
fn block_direct_frames_for_fronted_object_subjects(
    facts: &LinguisticFactStore<'_>,
    frames: &mut [GovernmentFrame<'_>],
) {
    fn candidate(frame: &GovernmentFrame<'_>) -> bool {
        frame.source == GovernmentFrameSource::VerbValencySeed
            && frame.is_conflict()
            && frame.model_ref.as_ref().and_then(|r| r.complement_kind())
                == Some(crate::morph::VerbGovernmentComplementKind::DirectObject)
    }
    if !frames.iter().any(candidate) {
        return;
    }
    let overt_pairs = facts
        .fronted_relative_witnesses()
        .iter()
        .filter(|witness| witness.front_role == FrontedNominalRole::DirectObject)
        .filter_map(|witness| {
            let subject = witness.subject_index?;
            (subject > witness.predicate_index).then_some((witness.predicate_index, subject))
        })
        .collect::<BTreeSet<_>>();
    if overt_pairs.is_empty() {
        return;
    }
    let confirmed = facts
        .clause_cores()
        .iter()
        .filter_map(|core| {
            let pair = (
                core.predicate.token_index.get(),
                core.subject.token_index.get(),
            );
            (overt_pairs.contains(&pair)
                && core.subject_position == ClauseSubjectPosition::Postposed
                && core.source == ClauseCoreSource::SubjectPredicateAgreement
                && core.is_finite_verbal()
                && core.is_actionable()
                && crate::morph::agreement_reading_support(
                    crate::morph::AgreementRelationKind::SubjectPredicate,
                    &core.subject.analyses,
                    &core.predicate.analyses,
                )
                .compatibility
                    == crate::morph::MorphCompatibility::Compatible)
                .then_some(pair)
        })
        .collect::<BTreeSet<_>>();
    for frame in frames.iter_mut().filter(|frame| candidate(frame)) {
        let pair = (
            frame.governor.token_index.get(),
            frame.dependent.token_index.get(),
        );
        if confirmed.contains(&pair) {
            frame.blockers.push(SuppressionReason::CompetingSubjectRole);
            finalize_government_frame_safety(frame);
        }
    }
}
