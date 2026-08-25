fn build_subject_predicate_relation<'a>(
    candidate: &SyntaxRelationCandidate<'a>,
    subject_index: usize,
    subject_token: Token<'a>,
    subject_readings: Vec<crate::morph::MorphAnalysis>,
    predicate_index: usize,
    predicate_token: Token<'a>,
    predicate_readings: Vec<crate::morph::MorphAnalysis>,
) -> Option<MorphosyntacticRelation<'a>> {
    let subject_analyses = project_subject_analyses(&subject_token, subject_readings);
    let predicate_readings = project_predicate_readings_for_explicit_pronoun_subject(
        &subject_analyses,
        predicate_readings,
    );
    if !readings_prove_predicate_role(&predicate_readings) {
        return None;
    }
    let predicate_analyses = project_predicate_analyses(predicate_readings);
    let subject_analyses =
        project_indeclinable_subject_analyses(subject_analyses, &predicate_analyses);
    if subject_analyses.is_empty() || predicate_analyses.is_empty() {
        return None;
    }
    let constraint = MorphosyntacticConstraint::Agreement(agreement_check_for_analyses(
        crate::morph::AgreementRelationKind::SubjectPredicate,
        &subject_analyses,
        &predicate_analyses,
    ));
    Some(morphosyntactic_relation(
        MorphosyntacticRelationKind::SubjectPredicateAgreement,
        MorphosyntacticRole::Subject,
        subject_index,
        subject_token,
        subject_analyses,
        MorphosyntacticRole::Predicate,
        predicate_index,
        predicate_token,
        predicate_analyses,
        candidate.span,
        candidate.confidence,
        candidate.blockers.clone(),
        constraint,
    ))
}
