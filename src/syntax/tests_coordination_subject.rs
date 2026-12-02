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
}

#[cfg(test)]
mod coordination_boundary_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    #[test]
    fn comma_before_incompatible_participle_does_not_extend_nominal_coordination() {
        let morph = MorphLexicon::parse_tsv(
            "проект\tпроект\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             и\tи\tCONJ\tindecl\n\
             система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             подготовленные\tподготовить\tPRTF\tnumber=plur|case=nom|adj_form=full|tense=past|voice=pass\n\
             командой\tкоманда\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n",
        );
        let store = LinguisticFactStore::new(
            "проект и система, подготовленные командой",
            &morph,
        );
        let group = store
            .coordination_groups()
            .iter()
            .find(|group| group.kind == CoordinationGroupKind::NominalSubject)
            .expect("nominal coordination");
        assert_eq!(
            group
                .members
                .iter()
                .map(|member| member.token.text)
                .collect::<Vec<_>>(),
            ["проект", "система"]
        );
        assert_eq!(group.agreement_number, Some(crate::morph::Number::Plural));
    }
}

#[cfg(test)]
mod additive_coordination_list_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    #[test]
    fn comma_list_with_final_i_proves_plural_subject_number() {
        let morph = MorphLexicon::parse_tsv(
            "проект\tпроект\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             модуль\tмодуль\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             и\tи\tCONJ\tindecl\n\
             готовы\tготовый\tADJS\tnumber=plur|adj_form=short\n\
             готов\tготовый\tADJS\tgender=masc|number=sing|adj_form=short\n",
        );
        let store = LinguisticFactStore::new("проект, система и модуль готовы", &morph);
        let group = store
            .coordination_groups()
            .iter()
            .find(|group| {
                group.kind == CoordinationGroupKind::NominalSubject && group.members.len() == 3
            })
            .expect("three-member nominal coordination");
        assert_eq!(group.agreement_number, Some(crate::morph::Number::Plural));
        assert_eq!(group.shared_cases, vec![crate::morph::Case::Nominative]);

        let conflict_store = LinguisticFactStore::new("проект, система и модуль готов", &morph);
        let edge = conflict_store
            .agreement_graph()
            .conflicts_by_kind(AgreementGraphEdgeKind::CoordinatedSubjectPredicate)
            .next()
            .expect("three-member coordinated subject conflict");
        let MorphosyntacticConstraint::Agreement(check) = &edge.constraint else {
            panic!("agreement constraint");
        };
        assert_eq!(check.conflicts[0].left, "Plural");
        assert_eq!(check.conflicts[0].right, "Singular");
    }
}

#[cfg(test)]
mod coordinated_short_predicate_projection_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    #[test]
    fn oblique_noun_homonym_does_not_hide_short_predicate_number_conflict() {
        let morph = MorphLexicon::parse_tsv(
            "проект\tпроект\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             и\tи\tCONJ\tindecl\n\
             модуль\tмодуль\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             готов\tгот\tNOUN\tgender=masc|number=plur|case=gen|animacy=inan\n\
             готов\tготовый\tADJS\tgender=masc|number=sing|adj_form=short\n",
        );
        let store = LinguisticFactStore::new("проект и модуль готов.", &morph);
        let edge = store
            .agreement_graph()
            .conflicts_by_kind(AgreementGraphEdgeKind::CoordinatedSubjectPredicate)
            .next()
            .expect("short predicate conflict");
        assert_eq!(edge.right.analyses.len(), 1);
        assert_eq!(edge.right.analyses[0].lemma, "готовый");
    }

    #[test]
    fn genitive_noun_homonym_before_semicolon_is_nominal_continuation_not_short_predicate() {
        let morph = MorphLexicon::parse_tsv(
            "положение\tположение\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n\
             и\tи\tCONJ\tindecl\n\
             вид\tвид\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             знаков\tзнак\tNOUN\tgender=masc|number=plur|case=gen|animacy=inan\n\
             знаков\tзнаковый\tADJS\tgender=masc|number=sing|adj_form=short\n",
        );
        let store = LinguisticFactStore::new("положение и вид знаков;", &morph);
        assert!(store
            .agreement_graph()
            .edges()
            .iter()
            .all(|edge| edge.kind != AgreementGraphEdgeKind::CoordinatedSubjectPredicate));
    }

    #[test]
    fn nominative_noun_homonym_blocks_short_predicate_projection() {
        let morph = MorphLexicon::parse_tsv(
            "проект\tпроект\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             и\tи\tCONJ\tindecl\n\
             модуль\tмодуль\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             термин\tтермин\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             термин\tтерминный\tADJS\tgender=masc|number=sing|adj_form=short\n",
        );
        let store = LinguisticFactStore::new("проект и модуль термин", &morph);
        assert!(store
            .agreement_graph()
            .edges()
            .iter()
            .all(|edge| edge.kind != AgreementGraphEdgeKind::CoordinatedSubjectPredicate));
    }
}

#[cfg(test)]
mod coordinated_object_clause_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    fn lexicon() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             журнал\tжурнал\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             журнал\tжурнал\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
             модуль\tмодуль\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             модуль\tмодуль\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
             читает\tчитать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             работает\tработать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             и\tи\tCONJ\tindecl\n",
        )
    }

    #[test]
    fn preceding_governor_blocks_false_coordinated_subject() {
        let morph = lexicon();
        for text in [
            "Сервис читает журнал, и модуль работает.",
            "Сервис читает журнал и модуль работает.",
        ] {
            let store = LinguisticFactStore::new(text, &morph);
            assert!(store.coordination_groups().iter().any(|g| g.members.len() == 2));
            assert!(store.agreement_graph().edges().iter().all(|edge| {
                edge.kind != AgreementGraphEdgeKind::CoordinatedSubjectPredicate
            }), "{text}");
        }
    }

    #[test]
    fn ordinary_coordinated_subject_number_conflict_remains() {
        let morph = lexicon();
        let store = LinguisticFactStore::new("Журнал и модуль работает.", &morph);
        assert!(store.agreement_graph()
            .conflicts_by_kind(AgreementGraphEdgeKind::CoordinatedSubjectPredicate)
            .next().is_some());
    }
}
