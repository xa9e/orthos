#[cfg(test)]
mod relative_pronoun_role_projection_tests {
    use super::*;
    use crate::morph::MorphLexicon;
    use crate::text::tokenize;

    fn object_fixture() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=nom\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=acc|animacy=inan\n\
             которую\tкоторый\tADJF\tgender=fem|number=sing|case=acc|animacy=inan\n\
             использует\tиспользовать\tVERB\tVERB|tran|number=sing|person=3|tense=pres|mood=ind\n\
             использует\tиспользовать\tVERB\tVERB|number=sing|person=3|tense=pres|mood=ind\n\
             оператор\tоператор\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             о\tо\tPREP\t\n\
             котором\tкоторый\tADJF\tgender=masc|number=sing|case=prep\n",
        )
    }

    #[test]
    fn transitive_relative_with_separate_subject_projects_direct_object_case() {
        let morph = object_fixture();
        let tokens = tokenize("Система, который использует оператор");
        let facts = LinguisticFactStore::from_tokens(
            "Система, который использует оператор",
            &tokens,
            &morph,
        );
        let relation = facts
            .morphosyntax()
            .relations_by_kind(MorphosyntacticRelationKind::RelativePronounAntecedentAgreement)
            .next()
            .expect("relative relation");
        assert!(relation.dependent.analyses.iter().all(|analysis| {
            analysis.features.case == Some(crate::morph::Case::Accusative)
        }));
        assert!(facts.disambiguation().eliminations.iter().any(|item| {
            item.constraint == DisambiguationConstraint::RelativePronounObjectProjection
                && item.form == "который"
        }));
    }

    #[test]
    fn transitive_relative_without_separate_subject_keeps_case_ambiguity() {
        let morph = object_fixture();
        let tokens = tokenize("Система, который использует");
        let facts = LinguisticFactStore::from_tokens(
            "Система, который использует",
            &tokens,
            &morph,
        );
        let relation = facts
            .morphosyntax()
            .relations_by_kind(MorphosyntacticRelationKind::RelativePronounAntecedentAgreement)
            .next()
            .expect("relative relation");
        assert!(relation.dependent.analyses.iter().any(|analysis| {
            analysis.features.case == Some(crate::morph::Case::Nominative)
        }));
        assert!(relation.dependent.analyses.iter().any(|analysis| {
            analysis.features.case == Some(crate::morph::Case::Accusative)
        }));
        assert!(!facts.disambiguation().eliminations.iter().any(|item| {
            item.constraint == DisambiguationConstraint::RelativePronounObjectProjection
        }));
    }

    #[test]
    fn preposed_explicit_subject_also_proves_relative_object() {
        let morph = object_fixture();
        let tokens = tokenize("Система, который оператор использует");
        let facts = LinguisticFactStore::from_tokens(
            "Система, который оператор использует",
            &tokens,
            &morph,
        );
        let relation = facts
            .morphosyntax()
            .relations_by_kind(MorphosyntacticRelationKind::RelativePronounAntecedentAgreement)
            .next()
            .expect("relative relation");
        assert!(relation.dependent.analyses.iter().all(|analysis| {
            analysis.features.case == Some(crate::morph::Case::Accusative)
        }));
    }

    #[test]
    fn preposition_governed_relative_is_never_projected_as_direct_object() {
        let morph = object_fixture();
        let tokens = tokenize("Система, о котором использует оператор");
        let facts = LinguisticFactStore::from_tokens(
            "Система, о котором использует оператор",
            &tokens,
            &morph,
        );
        assert!(!facts.disambiguation().eliminations.iter().any(|item| {
            item.constraint == DisambiguationConstraint::RelativePronounObjectProjection
        }));
    }
    #[test]
    fn relative_clause_fact_exposes_subject_object_and_unresolved_roles() {
        let morph = object_fixture();
        let subject_text = "Система, который работает";
        let subject_morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=nom\n\
             работает\tработать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );
        let subject = LinguisticFactStore::new(subject_text, &subject_morph);
        assert_eq!(
            subject.relative_clauses()[0].relative_role,
            RelativePronounClauseRole::Subject
        );

        let object = LinguisticFactStore::new("Система, который использует оператор", &morph);
        assert_eq!(
            object.relative_clauses()[0].relative_role,
            RelativePronounClauseRole::DirectObject
        );

        let unresolved = LinguisticFactStore::new("Система, о котором использует оператор", &morph);
        assert_eq!(
            unresolved.relative_clauses()[0].relative_role,
            RelativePronounClauseRole::Unresolved
        );
    }

    #[test]
    fn verb_prepositional_frame_proves_fronted_relative_object_case() {
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             о\tо\tPREP\tindecl\n\
             которую\tкоторый\tADJF\tgender=fem|number=sing|case=acc|animacy=inan\n\
             говорили\tговорить\tVERB\tVERB|intr|number=plur|tense=past|mood=ind\n",
        );
        let facts = LinguisticFactStore::new("Книга, о которую говорили", &morph);
        assert_eq!(facts.relative_clauses().len(), 1);
        assert_eq!(
            facts.relative_clauses()[0].relative_role,
            RelativePronounClauseRole::PrepositionalObject(crate::morph::Case::Prepositional)
        );
    }

    #[test]
    fn ambiguous_predicate_lemma_blocks_prepositional_relative_case_projection() {
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             о\tо\tPREP\tindecl\n\
             которую\tкоторый\tADJF\tgender=fem|number=sing|case=acc|animacy=inan\n\
             говорили\tговорить\tVERB\tVERB|intr|number=plur|tense=past|mood=ind\n\
             говорили\tболтать\tVERB\tVERB|intr|number=plur|tense=past|mood=ind\n",
        );
        let facts = LinguisticFactStore::new("Книга, о которую говорили", &morph);
        assert_eq!(facts.relative_clauses().len(), 1);
        assert_eq!(
            facts.relative_clauses()[0].relative_role,
            RelativePronounClauseRole::Unresolved
        );
    }

    #[test]
    fn reviewed_bare_government_proves_non_accusative_relative_object_role() {
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которой\tкоторый\tADJF\tgender=fem|number=sing|case=ins\n\
             управляет\tуправлять\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             оператор\tоператор\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        );
        let tokens = tokenize("Система, которой управляет оператор");
        let facts = LinguisticFactStore::from_tokens(
            "Система, которой управляет оператор",
            &tokens,
            &morph,
        );
        assert_eq!(
            facts.relative_clauses()[0].relative_role,
            RelativePronounClauseRole::GovernedObject(crate::morph::Case::Instrumental)
        );
        assert!(!facts.disambiguation().eliminations.iter().any(|item| {
            item.constraint == DisambiguationConstraint::RelativePronounSubjectProjection
        }));
    }

    #[test]
    fn governed_relative_object_uses_observed_case_but_abstains_on_unresolved_case() {
        let no_subject = MorphLexicon::parse_tsv(
            "сотрудник\tсотрудник\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             которому\tкоторый\tADJF\tgender=masc|number=sing|case=dat\n\
             помогает\tпомогать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );
        let facts = LinguisticFactStore::new("Сотрудник, которому помогает", &no_subject);
        assert_eq!(
            facts.relative_clauses()[0].relative_role,
            RelativePronounClauseRole::GovernedObject(crate::morph::Case::Dative)
        );

        let wrong_without_subject = MorphLexicon::parse_tsv(
            "сотрудник\tсотрудник\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen\n\
             помогает\tпомогать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );
        let facts = LinguisticFactStore::new("Сотрудник, которого помогает", &wrong_without_subject);
        assert_eq!(
            facts.relative_clauses()[0].relative_role,
            RelativePronounClauseRole::Unresolved
        );

        let multi_case = MorphLexicon::parse_tsv(
            "сотрудник\tсотрудник\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             которому\tкоторый\tADJF\tgender=masc|number=sing|case=dat\n\
             угрожает\tугрожать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             сбой\tсбой\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let facts = LinguisticFactStore::new("Сотрудник, которому угрожает сбой", &multi_case);
        assert_eq!(
            facts.relative_clauses()[0].relative_role,
            RelativePronounClauseRole::Unresolved
        );
    }
}
