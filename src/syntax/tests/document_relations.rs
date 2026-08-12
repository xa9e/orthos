    #[test]
    fn morphosyntax_document_exposes_preposition_case_government_conflict() {
        let lexicon = crate::morph::MorphLexicon::demo();
        let document = MorphosyntaxDocument::new("Согласно приказа, встреча перенесена.", &lexicon);

        let relation = document
            .relations_by_kind(MorphosyntacticRelationKind::PrepositionCaseGovernment)
            .find(|relation| relation.governor.token.text == "Согласно" && relation.dependent.token.text == "приказа")
            .expect("preposition government morphosyntactic relation");

        assert_eq!(relation.governor.role, MorphosyntacticRole::CaseGovernor);
        assert_eq!(relation.dependent.role, MorphosyntacticRole::GovernedNominal);
        assert!(relation.is_confident_rejection());
        assert_eq!(relation.constraint.explanation_label(), "government-conflict");
    }

    #[test]
    fn morphosyntax_document_uses_governing_component_inside_compound_numeral_phrase() {
        let lexicon = crate::morph::MorphLexicon::demo();
        let document = MorphosyntaxDocument::new("Сто двадцать два новых домов стояли рядом.", &lexicon);

        let relation = document
            .relations_by_kind(MorphosyntacticRelationKind::NumeralCaseNumberGovernment)
            .find(|relation| relation.governor.token.text == "два" && relation.dependent.token.text == "домов")
            .expect("compound numeral morphosyntactic relation");

        assert_eq!(relation.governor.role, MorphosyntacticRole::Quantifier);
        assert_eq!(relation.dependent.role, MorphosyntacticRole::QuantifiedHead);
        assert_eq!(relation.span.start, 0);
        assert_eq!(relation.constraint.explanation_label(), "quantity-conflict");
        assert!(relation.is_confident_rejection());
    }
