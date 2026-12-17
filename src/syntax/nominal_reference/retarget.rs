/// A noun homonym of the second modifier ("второй" = instrumental
/// "втора") can win a local case match precisely when the participle has
/// the wrong case. Correct the relation before projecting any graph edges.
/// Only the independently licensed, adjacent shared-head construction may
/// overrule that selection; a bare noun following a homonym is not enough.
fn retarget_shared_head_participles<'a, 'index>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    islands: &SyntacticIslandMap,
    document: &mut MorphosyntaxDocument<'a>,
    references: impl Fn() -> &'index NominalReferenceIndex,
) {
    for relation in &mut document.relations {
        if relation.kind != MorphosyntacticRelationKind::PostpositiveParticipleAgreement
            || !relation.is_confident_rejection()
        {
            continue;
        }
        let selected = relation.dependent.token_index;
        if !ambiguity
            .analyses_for_token(selected)
            .iter()
            .any(|a| a.pos.can_modify_noun())
        {
            continue;
        }
        let Some(noun) = following_word_after_plain_gap(tokens, selected.get()) else {
            continue;
        };
        let Some(comma) = next_non_whitespace_index(tokens, noun) else {
            continue;
        };
        let participle = relation.governor.token_index.get();
        if tokens[comma].text != ","
            || next_non_whitespace_index(tokens, comma) != Some(participle)
            || gap_has_newline(tokens, noun, participle)
            || !islands.can_link_tokens(selected.get(), participle)
        {
            continue;
        }
        let Some(candidate) = references()
            .for_head(crate::analysis::TokenIndex::new(noun))
            .iter()
            .find(|c| {
                c.kind == NominalReferenceKind::SharedHead && c.members.last() == Some(&selected)
            })
        else {
            continue;
        };
        relation.dependent = MorphosyntacticTerm {
            token_index: candidate.head,
            token: tokens[noun].clone(),
            role: MorphosyntacticRole::Head,
            analyses: candidate.head_readings.clone(),
        };
        relation.span = Span::new(tokens[noun].span.start, relation.governor.token.span.end);
        relation.constraint = MorphosyntacticConstraint::Agreement(agreement_check_for_analyses(
            crate::morph::AgreementRelationKind::AdjectiveNoun,
            &relation.governor.analyses,
            &relation.dependent.analyses,
        ));
        relation.confidence =
            downgrade_confidence_for_unknown_constraint(relation.confidence, &relation.constraint);
    }
}
