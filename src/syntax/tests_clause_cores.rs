#[cfg(test)]
mod clause_core_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    fn two_clause_lexicon() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "сеть\tсеть\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             сеть\tсеть\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             система\tсистема\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             работает\tработать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             отвечает\tотвечать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             заработала\tзаработать\tVERB\tintr|gender=fem|number=sing|tense=past|mood=ind|verb_form=finite\n\
             ожила\tожить\tVERB\tintr|gender=fem|number=sing|tense=past|mood=ind|verb_form=finite\n",
        )
    }

    #[test]
    fn postposed_inanimate_nom_acc_syncretism_forms_subject_predicate_relation() {
        let morph = two_clause_lexicon();
        let facts = LinguisticFactStore::new("Заработала сеть.", &morph);
        let relation = facts
            .morphosyntax()
            .relations_by_kind(MorphosyntacticRelationKind::SubjectPredicateAgreement)
            .find(|relation| relation.governor.token.text == "сеть")
            .expect("postposed subject relation");

        assert_eq!(relation.dependent.token.text, "Заработала");
        assert!(relation.is_actionable());
    }

    #[test]
    fn postposed_syncretic_object_does_not_steal_an_explicit_preposed_subject() {
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             система\tсистема\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             запускает\tзапускать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             сервисы\tсервис\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n\
             сервисы\tсервис\tNOUN\tgender=masc|number=plur|case=acc|animacy=inan\n",
        );
        let facts = LinguisticFactStore::new("Система запускает сервисы.", &morph);
        let relations = facts
            .morphosyntax()
            .relations_by_kind(MorphosyntacticRelationKind::SubjectPredicateAgreement)
            .collect::<Vec<_>>();

        assert!(relations.iter().any(|relation| {
            relation.governor.token.text == "Система"
                && relation.dependent.token.text == "запускает"
        }));
        assert!(!relations.iter().any(|relation| {
            relation.governor.token.text == "сервисы"
                && relation.dependent.token.text == "запускает"
        }));
    }

    #[test]
    fn unknown_capitalized_technical_subject_blocks_postposed_object_hypothesis() {
        let morph = MorphLexicon::parse_tsv(
            "запускает\tзапускать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             сервисы\tсервис\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n\
             сервисы\tсервис\tNOUN\tgender=masc|number=plur|case=acc|animacy=inan\n",
        );
        let facts = LinguisticFactStore::new("NET запускает сервисы.", &morph);

        assert!(!facts.morphosyntax().relations_by_kind(
            MorphosyntacticRelationKind::SubjectPredicateAgreement,
        ).any(|relation| {
            relation.governor.token.text == "сервисы"
                && relation.dependent.token.text == "запускает"
        }));
    }

    #[test]
    fn syncretic_postposed_object_needs_agreement_before_it_can_be_a_subject() {
        let morph = MorphLexicon::parse_tsv(
            "проверяет\tпроверять\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             документы\tдокумент\tNOUN\tnumber=plur|case=nom|animacy=inan\n\
             документы\tдокумент\tNOUN\tnumber=plur|case=acc|animacy=inan\n",
        );
        let facts = LinguisticFactStore::new("Проверяет документы.", &morph);

        assert!(!facts.morphosyntax().relations_by_kind(
            MorphosyntacticRelationKind::SubjectPredicateAgreement,
        ).any(|relation| {
            relation.governor.token.text == "документы"
                && relation.dependent.token.text == "Проверяет"
        }));
    }

    #[test]
    fn syncretic_postposed_subject_remains_available_when_agreement_supports_it() {
        let morph = MorphLexicon::parse_tsv(
            "работает\tработать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             сеть\tсеть\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             сеть\tсеть\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n",
        );
        let facts = LinguisticFactStore::new("Работает сеть.", &morph);

        assert!(facts.morphosyntax().relations_by_kind(
            MorphosyntacticRelationKind::SubjectPredicateAgreement,
        ).any(|relation| {
            relation.governor.token.text == "сеть"
                && relation.dependent.token.text == "Работает"
        }));
    }

    #[test]
    fn postposed_accusative_object_does_not_become_subject() {
        let morph = MorphLexicon::parse_tsv(
            "увидела\tувидеть\tVERB\ttran|gender=fem|number=sing|tense=past|mood=ind|verb_form=finite\n\
             кошку\tкошка\tNOUN\tgender=fem|number=sing|case=acc|animacy=anim\n",
        );
        let facts = LinguisticFactStore::new("Увидела кошку.", &morph);

        assert!(facts.clause_cores().is_empty());
    }

    #[test]
    fn clause_cores_resolve_competing_adjacent_relations_globally() {
        let morph = two_clause_lexicon();
        let facts = LinguisticFactStore::new("Когда сеть работает система отвечает.", &morph);
        let cores = facts.clause_cores();

        assert_eq!(cores.len(), 2);
        assert_eq!(cores[0].subject.token.text, "сеть");
        assert_eq!(cores[0].predicate.token.text, "работает");
        assert_eq!(cores[0].subject_position, ClauseSubjectPosition::Preposed);
        assert_eq!(cores[1].subject.token.text, "система");
        assert_eq!(cores[1].predicate.token.text, "отвечает");
        assert!(cores.iter().all(ClauseCore::is_finite_verbal));
    }

    #[test]
    fn clause_core_represents_postposed_and_preposed_subjects_uniformly() {
        let morph = two_clause_lexicon();
        let facts = LinguisticFactStore::new("Когда заработала сеть система ожила.", &morph);
        let cores = facts.clause_cores();

        assert_eq!(cores.len(), 2);
        assert_eq!(cores[0].predicate.token.text, "заработала");
        assert_eq!(cores[0].subject.token.text, "сеть");
        assert_eq!(cores[0].subject_position, ClauseSubjectPosition::Postposed);
        assert_eq!(cores[1].predicate.token.text, "ожила");
        assert_eq!(cores[1].subject.token.text, "система");
        assert_eq!(cores[1].subject_position, ClauseSubjectPosition::Preposed);
    }

    #[test]
    fn predicate_core_does_not_require_an_explicit_subject() {
        let morph = MorphLexicon::parse_tsv(
            "он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
             ушёл\tуйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n\
             потому\tпотому\tADVB\t\n\
             что\tчто\tCONJ\t\n\
             устал\tустать\tVERB\tgender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n",
        );
        let facts = LinguisticFactStore::new("Он ушёл потому что устал.", &morph);

        assert!(facts.predicate_cores().iter().any(|core| {
            core.predicate.token.text == "устал"
                && core.predicate_kind == ClausePredicateKind::FiniteVerb
                && core.is_actionable()
        }));
        assert!(facts.clause_cores().iter().all(|core| core.predicate.token.text != "устал"));
    }

    #[test]
    fn predicate_core_recovers_proven_fused_ne_finite_verb() {
        let morph = MorphLexicon::parse_tsv(
            "я\tя\tNPRO\tnumber=sing|case=nom|person=1\n\
             знаю\tзнать\tVERB\tnumber=sing|person=1|tense=pres|mood=ind|verb_form=finite\n",
        );
        let facts = LinguisticFactStore::new("Я знаю что незнаю ответ.", &morph);
        let recovered = facts
            .predicate_cores()
            .iter()
            .find(|core| core.predicate.token.text == "незнаю")
            .expect("recoverable predicate core");

        assert_eq!(recovered.source, PredicateCoreSource::RecoverableNegatedVerb);
        assert_eq!(recovered.normalized_surface.as_deref(), Some("знаю"));
        assert_eq!(recovered.predicate_kind, ClausePredicateKind::FiniteVerb);
        assert!(recovered.is_actionable());
        assert!(facts
            .clause_dependency_graph()
            .links()
            .iter()
            .any(|link| {
                link.marker.canonical == "что"
                    && link.parent_predicate.as_ref().is_some_and(|term| term.token.text == "знаю")
                    && link
                        .boundary_evidence_predicate
                        .as_ref()
                        .is_some_and(|term| term.token.text == "незнаю")
                    && link.proves_subordinate_boundary()
            }));
    }

    #[test]
    fn predicate_core_does_not_recover_unknown_or_lexicalized_ne_surface() {
        let morph = MorphLexicon::parse_tsv(
            "знаю\tзнать\tVERB\tnumber=sing|person=1|tense=pres|mood=ind|verb_form=finite\n\
             ненавидит\tненавидеть\tVERB\tnumber=sing|person=3|tense=pres|mood=ind|verb_form=finite\n",
        );
        let facts = LinguisticFactStore::new("Неведаю. Ненавидит.", &morph);

        assert!(facts
            .predicate_cores()
            .iter()
            .all(|core| core.predicate.token.text != "Неведаю"));
        let lexicalized = facts
            .predicate_cores()
            .iter()
            .find(|core| core.predicate.token.text == "Ненавидит")
            .expect("lexicalized verb predicate");
        assert_eq!(lexicalized.source, PredicateCoreSource::Morphology);
        assert!(lexicalized.normalized_surface.is_none());
    }

    #[test]
    fn predicate_core_accepts_imperative_but_rejects_infinitive() {
        let morph = MorphLexicon::parse_tsv(
            "включите\tвключить\tVERB\ttran|number=plur|person=2|mood=imp|verb_form=finite\n\
             делать\tделать\tINFN\tverb_form=infinitive\n",
        );
        let facts = LinguisticFactStore::new("Включите. Делать.", &morph);
        let predicates = facts
            .predicate_cores()
            .iter()
            .map(|core| core.predicate.token.text)
            .collect::<Vec<_>>();

        assert!(predicates.contains(&"Включите"));
        assert!(!predicates.contains(&"Делать"));
    }

    #[test]
    fn coordination_conjunction_homograph_never_becomes_clause_subject() {
        let morph = MorphLexicon::parse_tsv(
            "сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             отвечает\tотвечать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             и\tи\tCONJ\t\n\
             и\tи\tNOUN\tgender=masc|number=sing|case=nom|indecl|name\n\
             читает\tчитать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n",
        );
        let facts = LinguisticFactStore::new("Сервис отвечает и читает.", &morph);

        assert!(facts.clause_cores().iter().all(|core| core.subject.token.text != "и"));
        assert!(facts.morphosyntax().relations_by_kind(
            MorphosyntacticRelationKind::SubjectPredicateAgreement,
        ).all(|relation| relation.governor.token.text != "и"));
    }

    #[test]
    fn clause_core_exposes_nonverbal_predicate_kind() {
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             готова\tготовый\tADJS\tgender=fem|number=sing|adjective_form=short\n",
        );
        let facts = LinguisticFactStore::new("Система готова.", &morph);
        let core = facts.clause_cores().first().expect("clause core");

        assert_eq!(core.predicate_kind, ClausePredicateKind::ShortAdjective);
        assert!(!core.is_finite_verbal());
    }
}
