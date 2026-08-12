#[cfg(test)]
mod coordination_subject_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    fn lexicon() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "маша\tмаша\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             петя\tпетя\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             и\tи\tCONJ\tindecl\n\
             или\tили\tCONJ\tindecl\n\
             пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind|verb_form=finite|aspect=perf\n\
             пришли\tприйти\tVERB\tnumber=plur|tense=past|mood=ind|verb_form=finite|aspect=perf\n",
        )
    }

    #[test]
    fn additive_binary_subject_coordination_licenses_plural_predicate_edge() {
        let morph = lexicon();
        let store = LinguisticFactStore::new("маша и петя пришёл", &morph);
        let group = store
            .coordination_groups()
            .iter()
            .find(|group| group.kind == CoordinationGroupKind::NominalSubject)
            .expect("nominal subject coordination");

        assert_eq!(group.agreement_number, Some(crate::morph::Number::Plural));
        assert_eq!(group.shared_cases, vec![crate::morph::Case::Nominative]);
        assert_eq!(group.head_context.as_ref().map(|ctx| ctx.token.text), Some("пришёл"));
        let edge = store
            .agreement_graph()
            .conflicts_by_kind(AgreementGraphEdgeKind::CoordinatedSubjectPredicate)
            .next()
            .expect("coordinated subject number conflict");
        assert_eq!(edge.span, Span::new(0, "маша и петя пришёл".len()));
        let MorphosyntacticConstraint::Agreement(check) = &edge.constraint else {
            panic!("agreement constraint");
        };
        assert_eq!(check.compatibility, crate::morph::MorphCompatibility::Incompatible);
        assert_eq!(check.conflicts.len(), 1);
        assert_eq!(check.conflicts[0].feature, crate::morph::AgreementFeatureKind::Number);
        assert_eq!(check.conflicts[0].left, "Plural");
        assert_eq!(check.conflicts[0].right, "Singular");
    }

    #[test]
    fn plural_predicate_satisfies_additive_coordination() {
        let morph = lexicon();
        let store = LinguisticFactStore::new("маша и петя пришли", &morph);
        assert!(store
            .agreement_graph()
            .conflicts_by_kind(AgreementGraphEdgeKind::CoordinatedSubjectPredicate)
            .next()
            .is_none());
        assert!(store.agreement_graph().edges().iter().any(|edge| {
            edge.kind == AgreementGraphEdgeKind::CoordinatedSubjectPredicate
                && !edge.is_conflict()
        }));
    }

    #[test]
    fn disjunctive_subject_coordination_does_not_force_plural() {
        let morph = lexicon();
        let store = LinguisticFactStore::new("маша или петя пришёл", &morph);
        let group = store
            .coordination_groups()
            .iter()
            .find(|group| group.kind == CoordinationGroupKind::NominalSubject)
            .expect("disjunctive nominal coordination");
        assert_eq!(group.agreement_number, None);
        assert!(store
            .agreement_graph()
            .edges()
            .iter()
            .all(|edge| edge.kind != AgreementGraphEdgeKind::CoordinatedSubjectPredicate));
    }
}

    #[test]
    fn first_or_second_person_coordination_waits_for_person_resolution() {
        let morph = MorphLexicon::parse_tsv(
            "я\tя\tNPRO\tnumber=sing|person=1|case=nom\n\
             ты\tты\tNPRO\tnumber=sing|person=2|case=nom\n\
             и\tи\tCONJ\tindecl\n\
             идёт\tидти\tVERB\tnumber=sing|person=3|tense=pres|mood=ind|verb_form=finite|aspect=impf\n",
        );
        let store = LinguisticFactStore::new("я и ты идёт", &morph);
        assert!(store
            .agreement_graph()
            .edges()
            .iter()
            .all(|edge| edge.kind != AgreementGraphEdgeKind::CoordinatedSubjectPredicate));
    }
