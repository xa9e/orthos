/// Rechecks a modifier against the nominative case forced by an already proven
/// postposed subject relation.  This resolves pairs such as `использовались
/// старых методы`: local adjective-noun agreement can hide behind a shared
/// accusative reading, but the containing subject relation fixes `методы` as
/// nominative.
fn postposed_subject_case_locked_attributive_relations<'a>(
    tokens: &[Token<'a>],
    subject_relations: &[MorphosyntacticRelation<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut out = Vec::new();
    for subject_relation in subject_relations.iter().filter(|relation| {
        relation.kind == MorphosyntacticRelationKind::SubjectPredicateAgreement
            && relation.governor.role == MorphosyntacticRole::Subject
            && relation.dependent.role == MorphosyntacticRole::Predicate
            && relation.is_actionable()
    }) {
        let head_index = subject_relation.governor.token_index.get();
        let predicate_index = subject_relation.dependent.token_index.get();
        if predicate_index >= head_index {
            continue;
        }
        let Some(modifier_index) = previous_word_token(tokens, head_index) else {
            continue;
        };
        if predicate_index >= modifier_index
            || following_word_after_plain_gap(tokens, predicate_index) != Some(modifier_index)
            || following_word_after_plain_gap(tokens, modifier_index) != Some(head_index)
        {
            continue;
        }
        let Some(structural) = nominal_group_from_start(tokens, modifier_index, 1) else {
            continue;
        };
        if structural.head.token_index.get() != head_index {
            continue;
        }
        let Some(group) = resolve_nominal_group_roles(structural, analyses_for_token) else {
            continue;
        };
        let [modifier] = group.modifiers() else {
            continue;
        };
        if modifier.analyses().is_empty()
            || modifier.analyses().iter().any(|analysis| {
                !matches!(
                    analysis.pos,
                    crate::morph::PartOfSpeech::Adjective
                        | crate::morph::PartOfSpeech::Participle
                ) || analysis.features.normalized_tags.contains("subx")
            })
        {
            continue;
        }
        let nominative_head = subject_relation
            .governor
            .analyses
            .iter()
            .filter(|analysis| {
                analysis.pos == crate::morph::PartOfSpeech::Noun
                    && analysis.features.case == Some(crate::morph::Case::Nominative)
            })
            .cloned()
            .collect::<Vec<_>>();
        if nominative_head.is_empty()
            || attributive_relation_is_predicative_instrumental(
                tokens,
                modifier.structural().token_index.get(),
                head_index,
                modifier.analyses(),
                &nominative_head,
                analyses_for_token,
            )
        {
            continue;
        }
        let constraint = MorphosyntacticConstraint::Agreement(agreement_check_for_analyses(
            crate::morph::AgreementRelationKind::AdjectiveNoun,
            modifier.analyses(),
            &nominative_head,
        ));
        if !constraint.is_confident_rejection() {
            continue;
        }
        let structural = group.structural();
        let blockers = structural.blockers.clone();
        out.push(morphosyntactic_relation(
            MorphosyntacticRelationKind::AttributiveAgreement,
            MorphosyntacticRole::Modifier,
            modifier.structural().token_index.get(),
            modifier.structural().token.clone(),
            modifier.analyses().to_vec(),
            MorphosyntacticRole::Head,
            head_index,
            group.head().structural().token.clone(),
            nominative_head,
            Span::new(
                modifier.structural().token.span.start,
                group.head().structural().token.span.end,
            ),
            confidence_from_blockers(&blockers),
            blockers,
            constraint,
        ));
    }
    out
}
