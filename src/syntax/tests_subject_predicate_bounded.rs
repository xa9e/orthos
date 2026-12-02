#[cfg(test)]
mod subject_predicate_bounded_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    fn lexicon() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "ник\tник\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Name\n\
             просто\tпросто\tADVB\tindecl\n\
             повторило\tповторить\tVERB\tgender=neut|number=sing|tense=past|verb_form=finite\n\
             решение\tрешение\tNOUN\tgender=neut|number=sing|case=acc|animacy=inan\n",
        )
    }

    #[test]
    fn one_transparent_adverbial_word_can_bridge_subject_and_finite_predicate() {
        let facts = LinguisticFactStore::new("Ник просто повторило.", &lexicon());
        let relation = facts
            .morphosyntax()
            .relations()
            .iter()
            .find(|relation| {
                relation.kind == MorphosyntacticRelationKind::SubjectPredicateAgreement
                    && relation.governor.token.text == "Ник"
                    && relation.dependent.token.text == "повторило"
            })
            .expect("bounded subject-predicate relation");
        assert!(relation.is_actionable());
        assert!(relation.is_confident_rejection());
    }

    #[test]
    fn nominal_intermediate_word_is_not_transparent() {
        let facts = LinguisticFactStore::new("Ник решение повторило.", &lexicon());
        assert!(facts.morphosyntax().relations().iter().all(|relation| {
            !(relation.kind == MorphosyntacticRelationKind::SubjectPredicateAgreement
                && relation.governor.token.text == "Ник"
                && relation.dependent.token.text == "повторило")
        }));
    }
}

#[cfg(test)]
mod demonstrative_genitive_subject_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    #[test]
    fn demonstrative_genitive_tail_does_not_replace_nominative_head() {
        let morph = MorphLexicon::parse_tsv(
            "отправка\tотправка\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             того\tтот\tADJF\tgender=masc|number=sing|case=gen|adj_form=full\n\
             того\tтот\tADJF\tgender=masc|number=sing|case=acc|animacy=anim|adj_form=full\n\
             же\tже\tPRCL\tindecl\n\
             JSON\tJSON\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan|indecl\n\
             JSON\tJSON\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan|indecl\n\
             должна\tдолжный\tADJS\tgender=fem|number=sing|adj_form=short\n\
             должен\tдолжный\tADJS\tgender=masc|number=sing|adj_form=short\n",
        );
        for (text, conflict) in [
            ("Отправка того же JSON должна.", false),
            ("Отправка того же JSON должен.", true),
        ] {
            let facts = LinguisticFactStore::new(text, &morph);
            let relations = facts.morphosyntax().relations().iter().filter(|r| {
                r.kind == MorphosyntacticRelationKind::SubjectPredicateAgreement && r.is_actionable()
            }).collect::<Vec<_>>();
            assert!(relations.iter().any(|r| r.governor.token.text == "Отправка"
                && r.is_confident_rejection() == conflict), "{text}: {relations:?}");
            assert!(relations.iter().all(|r| r.governor.token.text != "JSON"), "{text}");
        }
    }
}

#[cfg(test)]
mod instrumental_measurement_subject_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    #[test]
    fn instrumental_dimension_blocks_unit_as_subject_without_hiding_other_subjects() {
        let morph = MorphLexicon::parse_tsv(
            "объёмом\tобъём\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n\
             размером\tразмер\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n\
             тб\tтб\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan|indecl\n\
             тб\tтб\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan|indecl\n\
             осталось\tостаться\tVERB\tgender=neut|number=sing|tense=past|verb_form=finite|mood=ind|intr\n\
             диск\tдиск\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        for text in ["На SSD объёмом 2 ТБ осталось 18% места.", "На SSD размером 2 ТБ осталось 18% места."] {
            let facts = LinguisticFactStore::new(text, &morph);
            assert!(facts.morphosyntax().relations().iter().all(|r| {
                r.kind != MorphosyntacticRelationKind::SubjectPredicateAgreement
                    || r.governor.token.text != "ТБ"
                    || !r.is_actionable()
            }), "{text}");
        }
        let facts = LinguisticFactStore::new("Диск осталось.", &morph);
        assert!(facts.morphosyntax().relations().iter().any(|r| {
            r.kind == MorphosyntacticRelationKind::SubjectPredicateAgreement
                && r.governor.token.text == "Диск" && r.is_confident_rejection()
        }));
        let tokens = crate::text::tokenize("2 ТБ осталось.");
        assert!(!subject_is_instrumental_measurement_tail(&tokens, 2, &|i| crate::morph::MorphAnalyzer::analyze(&morph, tokens[i].text)));
    }
}
