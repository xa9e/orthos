#[cfg(test)]
mod prepositional_scope_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    fn lexicon() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "новой\tновый\tADJF\tgender=fem|number=sing|case=prep|adj_form=full\n\
             новый\tновый\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             системе\tсистема\tNOUN\tgender=fem|number=sing|case=prep|animacy=inan\n\
             позднему\tпоздний\tADJF\tgender=masc|number=sing|case=dat|adj_form=full\n\
             вечеру\tвечер\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n\
             сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             работает\tработать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
",
        )
    }

    #[test]
    fn modifier_government_chain_becomes_actionable_scope_group() {
        let morph = lexicon();
        let text = "В новой системе сервис работает.";
        let facts = LinguisticFactStore::new(text, &morph);
        let scope = facts
            .prepositional_scope_groups()
            .iter()
            .find(|scope| scope.preposition.text == "В" && scope.head().text == "системе")
            .expect("prepositional scope group");

        assert!(scope.is_actionable());
        assert_eq!(scope.modifier_count(), 1);
        assert_eq!(&text[scope.span.start..scope.span.end], "В новой системе");
        assert_eq!(scope.governed_cases, vec![crate::morph::Case::Prepositional]);
        assert!(scope.blockers.is_empty());
    }

    #[test]
    fn dative_prepositional_scope_uses_registry_government() {
        let morph = lexicon();
        let text = "К позднему вечеру сервис работает.";
        let facts = LinguisticFactStore::new(text, &morph);
        let scope = facts
            .prepositional_scope_groups()
            .iter()
            .find(|scope| scope.preposition.text == "К" && scope.head().text == "вечеру")
            .expect("dative prepositional scope group");

        assert!(scope.is_actionable());
        assert_eq!(scope.governed_cases, vec![crate::morph::Case::Dative]);
        assert_eq!(&text[scope.span.start..scope.span.end], "К позднему вечеру");
    }

    #[test]
    fn modifier_agreement_conflict_blocks_scope_group() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("В новый системе сервис работает.", &morph);
        let scope = facts
            .prepositional_scope_groups()
            .iter()
            .find(|scope| scope.preposition.text == "В" && scope.head().text == "системе")
            .expect("blocked prepositional scope candidate");

        assert!(!scope.is_actionable());
        assert!(scope.blockers.contains(
            &PrepositionalScopeBlocker::ModifierAgreementConflict
        ));
    }


}
