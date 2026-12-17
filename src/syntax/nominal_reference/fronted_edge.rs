impl<'a> LinguisticFactStore<'a> {
    /// A fronted nominal licenses a genitive relative, not an antecedent.
    /// Resolve the latter independently, before the comma, without consulting
    /// the pronoun's number or gender. Both the checker and the debug view
    /// must evaluate the same surviving readings and the same attachment.
    pub(crate) fn fronted_relative_edge(
        &self,
        witness: &FrontedRelativeWitness,
    ) -> Option<AgreementGraphEdge<'a>> {
        use crate::analysis::TokenIndex;
        use crate::morph::Case;

        let readings = |index| self.ambiguity.analyses_for_token(TokenIndex::new(index));
        let head = resolve_fronted_relative_antecedent_before(
            &self.tokens,
            witness.comma_index,
            &|index| readings(index).to_vec(),
        )?;
        let mut relative =
            project_relative_pronoun_analyses(readings(witness.relative_index).to_vec());
        // In "код которого инженер проверил" the noun, not the
        // syncretic pronoun, fills the direct-object slot. Only a proven
        // object with a separate subject can narrow the repair paradigm.
        // An unresolved role is not permission to pick a convenient case.
        if witness.front_role == FrontedNominalRole::DirectObject && witness.subject_index.is_some()
        {
            relative.retain(|a| a.features.case == Some(Case::Genitive));
        }
        self.fronted_agreement_edge(witness.relative_index, head, relative)
    }

    /// Shared construction for the contextual edge and the legacy
    /// report-only sparse-lexicon fallback. Neither may compete with an
    /// ordinary graph-owned relative or cross a syntactic island.
    pub(crate) fn fronted_agreement_edge(
        &self,
        relative_index: usize,
        (head_index, head): (usize, Vec<crate::morph::MorphAnalysis>),
        relative: Vec<crate::morph::MorphAnalysis>,
    ) -> Option<AgreementGraphEdge<'a>> {
        use crate::analysis::TokenIndex;
        let pronoun = TokenIndex::new(relative_index);
        let kind = AgreementGraphEdgeKind::RelativePronounAntecedent;
        if relative.is_empty()
            || head_index >= relative_index
            || !self.islands.can_link_tokens(head_index, relative_index)
            || self
                .agreement_graph()
                .edges_for_token(pronoun)
                .any(|e| e.kind == kind && e.left.token_index == pronoun)
        {
            return None;
        }
        let antecedent = self.tokens.get(head_index)?;
        let token = self.tokens.get(relative_index)?;
        let span = Span::new(antecedent.span.start, token.span.end);
        if crate::technical::span_overlaps_grammar_opaque(&self.technical, span) {
            return None;
        }
        let constraint = MorphosyntacticConstraint::Agreement(agreement_check_for_analyses(
            crate::morph::AgreementRelationKind::RelativePronounAntecedent,
            &head,
            &relative,
        ));
        Some(AgreementGraphEdge {
            kind,
            left: MorphosyntacticTerm {
                token_index: pronoun,
                token: token.clone(),
                role: MorphosyntacticRole::RelativePronoun,
                analyses: relative,
            },
            right: MorphosyntacticTerm {
                token_index: TokenIndex::new(head_index),
                token: antecedent.clone(),
                role: MorphosyntacticRole::Antecedent,
                analyses: head,
            },
            span,
            confidence: downgrade_confidence_for_unknown_constraint(
                SyntaxConfidence::Strong,
                &constraint,
            ),
            constraint,
            blockers: Vec::new(),
        })
    }
}
