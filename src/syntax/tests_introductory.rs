#[cfg(test)]
mod introductory_construction_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    #[test]
    fn stable_initial_phrase_is_fact_even_when_comma_is_missing() {
        let morph = MorphLexicon::demo();
        let facts = LinguisticFactStore::new("Как правило сервис работает.", &morph);
        let construction = facts
            .introductory_constructions()
            .first()
            .expect("introductory construction");

        assert_eq!(construction.kind, IntroductoryConstructionKind::StableInitialPhrase);
        assert_eq!(construction.canonical, "как правило");
        assert!(construction.comma_span.is_none());
        assert!(construction.requires_closing_comma());
        assert!(construction.is_actionable());
    }

    #[test]
    fn existing_comma_is_part_of_introductory_fact_state() {
        let morph = MorphLexicon::demo();
        let facts = LinguisticFactStore::new("В частности, сервис работает.", &morph);
        let construction = facts
            .introductory_constructions()
            .first()
            .expect("introductory construction");

        assert_eq!(construction.canonical, "в частности");
        assert!(construction.comma_span.is_some());
        assert!(!construction.requires_closing_comma());
        assert!(construction.continuation_token.is_some());
    }

    #[test]
    fn stable_phrase_is_not_promoted_outside_sentence_initial_position() {
        let morph = MorphLexicon::demo();
        let facts = LinguisticFactStore::new("Сервис, как правило, работает.", &morph);
        assert!(facts.introductory_constructions().is_empty());
    }
}
