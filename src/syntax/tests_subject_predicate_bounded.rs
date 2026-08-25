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
