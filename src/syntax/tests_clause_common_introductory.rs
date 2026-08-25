#[cfg(test)]
mod clause_common_introductory_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    fn lexicon() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             воркер\tворкер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             отвечает\tотвечать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             читает\tчитать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n",
        )
    }

    #[test]
    fn stable_introductory_construction_can_scope_two_coordinated_clauses() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "Как правило, сервис отвечает, и воркер читает.",
            &morph,
        );
        let link = facts
            .clause_coordination_links()
            .first()
            .expect("clause coordination link");

        assert_eq!(link.kind, ClauseCoordinationKind::CommonInitialElement);
        let common = link.common_element.as_ref().expect("common introductory element");
        assert_eq!(
            common.kind,
            ClauseCommonElementKind::InitialIntroductoryConstruction
        );
        assert_eq!(common.surface, "как правило");
        assert!(common.source_introductory_construction.is_some());
        assert!(link.forbids_comma_due_to_common_element());
    }

    #[test]
    fn missing_introductory_comma_does_not_license_common_scope_yet() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "Как правило сервис отвечает, и воркер читает.",
            &morph,
        );
        let link = facts
            .clause_coordination_links()
            .first()
            .expect("clause coordination link");

        assert_eq!(link.kind, ClauseCoordinationKind::IndependentClauses);
        assert!(link.common_element.is_none());
    }
}
