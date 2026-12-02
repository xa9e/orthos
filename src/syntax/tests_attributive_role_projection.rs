#[cfg(test)]
mod attributive_role_projection_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    fn lexicon() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "этой\tэтот\tADJF\tgender=fem|number=sing|case=gen|adj_form=full\n\
             этой\tэтот\tADJF\tgender=fem|number=sing|case=dat|adj_form=full\n\
             этой\tэтот\tADJF\tgender=fem|number=sing|case=ins|adj_form=full\n\
             минут\tминута\tNOUN\tgender=fem|number=plur|case=gen|animacy=inan\n\
             минут\tминуть\tVERB\tnumber=plur|tense=past|verb_form=finite\n\
             минуты\tминута\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
             каждый\tкаждый\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             каждый\tкаждый\tADJF\tgender=masc|number=sing|case=acc|adj_form=full\n\
             каждым\tкаждый\tADJF\tgender=masc|number=sing|case=ins|adj_form=full\n\
             кустом\tкуст\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n\
             мою\tмой\tADJF\tgender=fem|number=sing|case=acc|adj_form=full\n\
             мою\tмыть\tVERB\tnumber=sing|person=1|tense=pres|verb_form=finite\n\
             замечание\tзамечание\tNOUN\tgender=neut|number=sing|case=acc|animacy=inan\n",
        )
    }

    #[test]
    fn preposition_locks_verb_homonym_into_nominal_head_role() {
        let facts = LinguisticFactStore::new("С этой минут.", &lexicon());
        let relation = facts
            .morphosyntax()
            .relations()
            .iter()
            .find(|relation| {
                relation.kind == MorphosyntacticRelationKind::AttributiveAgreement
                    && relation.governor.token.text == "этой"
                    && relation.dependent.token.text == "минут"
            })
            .expect("preposition-locked attributive relation");
        assert_eq!(
            relation.constraint.compatibility(),
            crate::morph::MorphCompatibility::Incompatible
        );
    }

    #[test]
    fn preposition_locks_adjacent_head_even_when_later_noun_is_compatible() {
        let facts = LinguisticFactStore::new("Под каждый кустом рай.", &lexicon());
        let relation = facts
            .morphosyntax()
            .relations()
            .iter()
            .find(|relation| {
                relation.kind == MorphosyntacticRelationKind::AttributiveAgreement
                    && relation.governor.token.text == "каждый"
                    && relation.dependent.token.text == "кустом"
            })
            .expect("local prepositional modifier-head relation");
        assert_eq!(
            relation.constraint.compatibility(),
            crate::morph::MorphCompatibility::Incompatible
        );
    }

    #[test]
    fn verb_modifier_homonym_without_preposition_stays_conservative() {
        let facts = LinguisticFactStore::new("Мою замечание.", &lexicon());
        assert!(facts.morphosyntax().relations().iter().all(|relation| {
            !(relation.kind == MorphosyntacticRelationKind::AttributiveAgreement
                && relation.governor.token.text == "Мою")
        }));
    }

    #[test]
    fn postpredicate_particle_locks_pronominal_modifier_role() {
        let morph = MorphLexicon::parse_tsv(
            "поняла\tпонять\tVERB\tgender=fem|number=sing|tense=past|verb_form=finite\n\
             же\tже\tPRCL\t\n\
             мою\tмой\tADJF\tApro|gender=fem|number=sing|case=acc|adj_form=full\n\
             мою\tмыть\tVERB\tnumber=sing|person=1|tense=pres|verb_form=finite\n\
             замечание\tзамечание\tNOUN\tgender=neut|number=sing|case=acc|animacy=inan\n",
        );
        let facts = LinguisticFactStore::new("Поняла же мою замечание.", &morph);
        let relation = facts
            .morphosyntax()
            .relations()
            .iter()
            .find(|relation| {
                relation.kind == MorphosyntacticRelationKind::AttributiveAgreement
                    && relation.governor.token.text == "мою"
                    && relation.dependent.token.text == "замечание"
            })
            .expect("postpredicate pronominal modifier relation");
        assert_eq!(
            relation.constraint.compatibility(),
            crate::morph::MorphCompatibility::Incompatible
        );
    }

    #[test]
    fn pronominal_verb_homonym_without_postpredicate_context_stays_unresolved() {
        let facts = LinguisticFactStore::new("Мою замечание.", &lexicon());
        assert!(facts.morphosyntax().relations().iter().all(|relation| {
            !(relation.kind == MorphosyntacticRelationKind::AttributiveAgreement
                && relation.governor.token.text == "Мою")
        }));
    }
}

#[cfg(test)]
mod prepositional_genitive_attachment_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    #[test]
    fn preposition_does_not_force_a_licensed_noun_into_modifier_role() {
        let morph = MorphLexicon::parse_tsv(
            "данных\tданные\tNOUN\tnumber=plur|case=gen|animacy=inan\n\
             данных\tданный\tADJF\tnumber=plur|case=gen|adj_form=full\n\
             новых\tновый\tADJF\tnumber=plur|case=gen|adj_form=full\n\
             новом\tновое\tNOUN\tgender=neut|number=sing|case=loc|animacy=inan\n\
             новом\tновый\tADJF\tgender=neut|number=sing|case=loc|adj_form=full\n\
             конфигурации\tконфигурация\tNOUN\tgender=fem|number=sing|case=loc|animacy=inan\n\
             конфигурации\tконфигурация\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
             времени\tвремя\tNOUN\tgender=neut|number=sing|case=gen|animacy=inan\n",
        );
        for (text, head, conflict) in [("Для данных времени.", "времени", false), ("Для новых времени.", "времени", true), ("В новом конфигурации.", "конфигурации", true)] {
            let facts = LinguisticFactStore::new(text, &morph);
            assert_eq!(facts.morphosyntax().relations().iter().any(|r| {
                r.kind == MorphosyntacticRelationKind::AttributiveAgreement
                    && r.dependent.token.text == head && r.is_confident_rejection()
            }), conflict, "{text}");
        }
    }
}
