#[cfg(test)]
mod clause_coordination_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    fn lexicon() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             сеть\tсеть\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             сеть\tсеть\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             работает\tработать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             воркер\tворкер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             очередь\tочередь\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             отвечает\tотвечать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             отвечал\tотвечать\tVERB\tintr|gender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n\
             читает\tчитать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             пишет\tписать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             отправляет\tотправлять\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             логгер\tлоггер\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             утром\tутром\tADVB\tindecl\n\
             утром\tутро\tNOUN\tgender=neut|number=sing|case=inst|animacy=inan\n\
             вчера\tвчера\tADVB\tindecl\n\
             сегодня\tсегодня\tADVB\tindecl\n\
             в\tв\tPREP\tindecl\n\
             новой\tновый\tADJF\tgender=fem|number=sing|case=prep|adj_form=full\n\
             системе\tсистема\tNOUN\tgender=fem|number=sing|case=prep|animacy=inan\n\
             старом\tстарый\tADJF\tgender=masc|number=sing|case=prep|adj_form=full\n\
             кеше\tкеш\tNOUN\tgender=masc|number=sing|case=prep|animacy=inan\n\
             похолодало\tпохолодать\tVERB\tnumber=sing|gender=neut|tense=past|mood=ind|verb_form=finite\n\
             пошёл\tпойти\tVERB\tintr|number=sing|gender=masc|tense=past|mood=ind|verb_form=finite\n\
             снег\tснег\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        )
    }

    #[test]
    fn distinct_explicit_subjects_form_independent_clause_link() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Сервис отвечает и воркер читает очередь.", &morph);
        let link = facts
            .clause_coordination_links()
            .first()
            .expect("clause coordination link");

        assert_eq!(link.kind, ClauseCoordinationKind::IndependentClauses);
        assert_eq!(link.left_subject.as_ref().unwrap().token.text, "Сервис");
        assert_eq!(link.right_subject.as_ref().unwrap().token.text, "воркер");
        assert!(link.shared_subject.is_none());
        assert!(link.common_element.is_none());
        assert!(link.requires_comma());
    }

    #[test]
    fn compatible_second_predicate_inherits_explicit_shared_subject() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Сервис отвечает и читает очередь.", &morph);
        let link = facts
            .clause_coordination_links()
            .first()
            .expect("shared-subject coordination link");

        assert_eq!(link.kind, ClauseCoordinationKind::SharedSubjectPredicates);
        assert_eq!(link.shared_subject.as_ref().unwrap().token.text, "Сервис");
        assert!(!link.requires_comma());
    }

    #[test]
    fn initial_adverbial_is_typed_as_common_element_for_two_clauses() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "Утром сервис отвечает, и воркер читает очередь.",
            &morph,
        );
        let link = facts
            .clause_coordination_links()
            .first()
            .expect("common-element coordination link");

        assert_eq!(link.kind, ClauseCoordinationKind::CommonInitialElement);
        let common = link.common_element.as_ref().expect("common initial element");
        assert_eq!(common.kind, ClauseCommonElementKind::InitialAdverbial);
        assert_eq!(common.token.text, "Утром");
        assert!(link.comma_span.is_some());
        assert!(link.forbids_comma_due_to_common_element());
    }

    #[test]
    fn common_initial_adverbial_supports_impersonal_predication() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Утром похолодало, и пошёл снег.", &morph);
        let link = facts
            .clause_coordination_links()
            .first()
            .expect("impersonal common-element coordination link");

        assert_eq!(link.kind, ClauseCoordinationKind::CommonInitialElement);
        assert_eq!(link.common_element.as_ref().unwrap().token.text, "Утром");
        assert!(link.forbids_comma_due_to_common_element());
    }

    #[test]
    fn multiword_initial_prepositional_scope_is_common_element() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "В новой системе сервис отвечает, и воркер читает очередь.",
            &morph,
        );
        let link = facts
            .clause_coordination_links()
            .first()
            .expect("multiword common-element coordination link");

        assert_eq!(link.kind, ClauseCoordinationKind::CommonInitialElement);
        let common = link.common_element.as_ref().expect("multiword common prepositional phrase");
        assert_eq!(
            common.kind,
            ClauseCommonElementKind::InitialPrepositionalPhrase
        );
        assert_eq!(common.surface, "В новой системе");
        assert!(link.forbids_comma_due_to_common_element());
    }

    #[test]
    fn right_multiword_prepositional_scope_blocks_left_common_scope() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "В новой системе сервис отвечает, и в старом кеше воркер читает очередь.",
            &morph,
        );
        let link = facts
            .clause_coordination_links()
            .first()
            .expect("independent multiword-scope link");

        assert_eq!(link.kind, ClauseCoordinationKind::IndependentClauses);
        assert!(link.common_element.is_none());
        assert!(link.comma_span.is_some());
    }

    #[test]
    fn proven_initial_prepositional_phrase_is_common_element() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "В системе сервис отвечает, и воркер читает очередь.",
            &morph,
        );
        let link = facts
            .clause_coordination_links()
            .first()
            .expect("prepositional common-element link");

        assert_eq!(link.kind, ClauseCoordinationKind::CommonInitialElement);
        let common = link.common_element.as_ref().expect("common prepositional phrase");
        assert_eq!(
            common.kind,
            ClauseCommonElementKind::InitialPrepositionalPhrase
        );
        assert_eq!(common.surface, "В системе");
        assert!(link.forbids_comma_due_to_common_element());
    }

    #[test]
    fn right_local_prepositional_phrase_blocks_left_common_scope() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "В системе сервис отвечает, и в кеше воркер читает очередь.",
            &morph,
        );
        let link = facts
            .clause_coordination_links()
            .first()
            .expect("independent clause link");

        assert_eq!(link.kind, ClauseCoordinationKind::IndependentClauses);
        assert!(link.common_element.is_none());
        assert!(link.comma_span.is_some());
    }

    #[test]
    fn initial_subordinate_clause_can_be_typed_as_common_scope() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "Когда сеть работает, сервис отвечает, и воркер читает очередь.",
            &morph,
        );
        let link = facts
            .clause_coordination_links()
            .first()
            .expect("common-subordinate coordination link");

        assert_eq!(link.kind, ClauseCoordinationKind::CommonInitialElement);
        let common = link.common_element.as_ref().expect("common subordinate clause");
        assert_eq!(common.kind, ClauseCommonElementKind::InitialSubordinateClause);
        assert_eq!(common.surface, "Когда сеть работает");
        assert!(common.source_dependency_link.is_some());
        assert!(link.forbids_comma_due_to_common_element());
    }

    #[test]
    fn right_local_adverbial_blocks_initial_subordinate_common_scope() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "Когда сеть работает, сервис отвечает, и сегодня воркер читает очередь.",
            &morph,
        );
        let link = facts
            .clause_coordination_links()
            .first()
            .expect("independent coordination link");

        assert_eq!(link.kind, ClauseCoordinationKind::IndependentClauses);
        assert!(link.common_element.is_none());
        assert!(link.comma_span.is_some());
    }

    #[test]
    fn mismatched_main_predicate_tense_blocks_initial_subordinate_common_scope() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "Когда сеть работает, сервис отвечал, и воркер читает очередь.",
            &morph,
        );
        let link = facts
            .clause_coordination_links()
            .first()
            .expect("independent coordination link");

        assert_eq!(link.kind, ClauseCoordinationKind::IndependentClauses);
        assert!(link.common_element.is_none());
        assert!(link.comma_span.is_some());
    }

    #[test]
    fn shared_subject_propagates_across_predicate_chain() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "Сервис читает и пишет и отправляет.",
            &morph,
        );
        let links = facts.clause_coordination_links();
        assert_eq!(links.len(), 2);
        assert!(links.iter().all(|link| {
            link.kind == ClauseCoordinationKind::SharedSubjectPredicates
                && link.shared_subject.as_ref().is_some_and(|subject| {
                    subject.token.text == "Сервис"
                })
        }));
        assert!(!links[0].left_subject_inherited);
        assert!(links[1].left_subject_inherited);
    }

    #[test]
    fn explicit_subject_propagates_between_independent_clause_links() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "Сервис отвечает и воркер читает и логгер пишет.",
            &morph,
        );
        let links = facts.clause_coordination_links();

        assert_eq!(links.len(), 2);
        assert!(links.iter().all(|link| {
            link.kind == ClauseCoordinationKind::IndependentClauses
                && link.requires_comma()
        }));
        assert_eq!(links[1].left_subject.as_ref().unwrap().token.text, "воркер");
        assert!(links[1].left_subject_inherited);
        assert_eq!(links[1].right_subject.as_ref().unwrap().token.text, "логгер");
    }

    #[test]
    fn right_local_adverbial_prevents_false_common_element_scope() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "Вчера сервис отвечает, и сегодня воркер читает очередь.",
            &morph,
        );
        let link = facts
            .clause_coordination_links()
            .first()
            .expect("independent coordination link");

        assert_eq!(link.kind, ClauseCoordinationKind::IndependentClauses);
        assert!(link.common_element.is_none());
        assert!(link.comma_span.is_some());
        assert!(!link.forbids_comma_due_to_common_element());
    }

    #[test]
    fn preposition_initial_homonym_is_not_a_fallback_subject() {
        let morph = MorphLexicon::parse_tsv(
            "в\tв\tNOUN\tAbbr|Fixd|case=nom|number=sing\n\
             работает\tработать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n",
        );
        let text = "в работает";
        let tokens = crate::text::tokenize(text);
        let ambiguity = AmbiguityModel::from_tokens(&tokens, &morph);
        let facts = LinguisticFactStore::new(text, &morph);
        let predicate = facts.predicate_cores().first().expect("finite predicate");
        assert!(local_preposed_subject(&tokens, &ambiguity, 0, predicate).is_none());
    }

    #[test]
    fn nominal_coordination_cannot_cross_proven_subordinate_boundary() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "Сервис читает очередь и очередь, если воркер работает.",
            &morph,
        );
        let link = facts.clause_coordination_links().first().expect("candidate link");
        assert!(link.blockers.contains(&ClauseCoordinationBlocker::InterveningSubordinateBoundary), "{link:?}");
        assert!(!link.requires_comma());
        assert!(!link.is_actionable());
    }

    #[test]
    fn unmarked_homogeneous_condition_blocks_unproven_independence() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "Сервис отвечает, если воркер работает и сеть отвечает.",
            &morph,
        );
        let link = facts.clause_coordination_links().first().expect("candidate link");
        assert!(link.blockers.contains(&ClauseCoordinationBlocker::PossibleHomogeneousSubordinate), "{link:?}");
        assert!(!link.requires_comma());
    }

    #[test]
    fn explicit_comma_after_condition_is_not_a_homogeneous_scope_proof() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "Сервис отвечает, если воркер работает, и сеть отвечает.",
            &morph,
        );
        let link = facts.clause_coordination_links().first().expect("candidate link");
        assert!(!link.blockers.contains(&ClauseCoordinationBlocker::PossibleHomogeneousSubordinate), "{link:?}");
        assert!(!link.forbids_comma_due_to_common_element());
    }

    #[test]
    fn initial_condition_does_not_block_independent_main_clauses() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "Если сеть работает, сервис отвечал и воркер читает очередь.",
            &morph,
        );
        let link = facts.clause_coordination_links().first().expect("candidate link");
        assert!(link.requires_comma(), "{link:?}");
    }
}
