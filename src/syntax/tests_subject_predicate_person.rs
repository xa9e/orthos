#[cfg(test)]
mod subject_predicate_person_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    #[test]
    fn first_person_subject_removes_incompatible_imperative_homonym() {
        let morph = MorphLexicon::parse_tsv(
            "я\tя\tNPRO\tnumber=sing|case=nom|person=1\n\
             пришли\tприйти\tVERB\tnumber=plur|tense=past|mood=ind\n\
             пришли\tприслать\tVERB\tnumber=sing|person=2|mood=impr\n",
        );
        let store = LinguisticFactStore::new("Я пришли", &morph);
        let edge = store
            .agreement_graph()
            .conflicts_by_kind(AgreementGraphEdgeKind::SubjectPredicate)
            .next()
            .expect("number conflict after imperative homonym projection");
        let MorphosyntacticConstraint::Agreement(check) = &edge.constraint else {
            panic!("agreement constraint");
        };
        assert!(check.conflicts.iter().any(|conflict| {
            conflict.feature == crate::morph::AgreementFeatureKind::Number
                && conflict.left == "Singular"
                && conflict.right == "Plural"
        }));
        assert!(edge
            .right
            .analyses
            .iter()
            .all(|analysis| analysis.features.mood != Some(crate::morph::Mood::Imperative)));
    }

    #[test]
    fn second_person_subject_keeps_imperative_homonym_ambiguous() {
        let morph = MorphLexicon::parse_tsv(
            "ты\tты\tNPRO\tnumber=sing|case=nom|person=2\n\
             пришли\tприйти\tVERB\tnumber=plur|tense=past|mood=ind\n\
             пришли\tприслать\tVERB\tnumber=sing|person=2|mood=impr\n",
        );
        let store = LinguisticFactStore::new("Ты пришли", &morph);
        assert!(store
            .agreement_graph()
            .conflicts_by_kind(AgreementGraphEdgeKind::SubjectPredicate)
            .next()
            .is_none());
    }
}

    #[test]
    fn fact_store_prefers_curated_pronoun_over_external_letter_homonym() {
        let mut morph = crate::morph::MorphLexicon::parse_tsv(
            "я\tя\tNOUN\tgender=common|number=sing|case=nom|animacy=inan|Name|Abbr\topencorpora:letter:ya\topencorpora:letter:ya\topencorpora\n\
             пришли\tприйти\tVERB\tnumber=plur|tense=past|mood=ind\topencorpora:priyti\topencorpora:priyti\topencorpora\n\
             пришли\tприслать\tVERB\tnumber=sing|person=2|mood=impr\topencorpora:prislat\topencorpora:prislat\topencorpora\n",
        );
        morph.merge(crate::morph::MorphLexicon::curated_project_supplement());
        let store = LinguisticFactStore::new("Я пришли", &morph);
        let edge = store
            .agreement_graph()
            .conflicts_by_kind(AgreementGraphEdgeKind::SubjectPredicate)
            .next()
            .expect("curated pronoun should drive syntax conflict");
        assert!(edge.left.analyses.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Pronoun && analysis.lemma == "я"
        }));
    }
