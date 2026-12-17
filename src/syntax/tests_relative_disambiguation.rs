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

    fn role_contrasts() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "студенты\tстудент\tNOUN\tgender=masc|number=plur|case=nom|animacy=anim\n\
             система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             сервер\tсервер\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             и\tи\tCONJ\tindecl\n\
             клиент\tклиент\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             код\tкод\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             код\tкод\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
             которой\tкоторый\tADJF\tgender=fem|number=sing|case=gen|adj_form=full\n\
             которой\tкоторый\tADJF\tgender=fem|number=sing|case=ins|adj_form=full\n\
             используют\tиспользовать\tVERB\tVERB|tran|number=plur|person=3|tense=pres|mood=ind\n\
             разработчикам\tразработчик\tNOUN\tgender=masc|number=plur|case=dat|animacy=anim\n\
             оператор\tоператор\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             оператор\tоператор\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             оператор\tоператор\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
             которая\tкоторый\tADJF\tgender=fem|number=sing|case=nom|adj_form=full\n\
             использует\tиспользовать\tVERB\tVERB|tran|number=sing|person=3|tense=pres|mood=ind\n\
             модели\tмодель\tNOUN\tgender=fem|number=plur|case=nom|animacy=inan\n\
             модели\tмодель\tNOUN\tgender=fem|number=plur|case=acc|animacy=inan\n\
             модели\tмодель\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
             пределы\tпредел\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n\
             инженер\tинженер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             которые\tкоторый\tADJF\tnumber=plur|case=nom|adj_form=full\n\
             которые\tкоторый\tADJF\tnumber=plur|case=acc|adj_form=full|animacy=inan\n\
             которых\tкоторый\tADJF\tnumber=plur|case=gen|adj_form=full\n\
             которых\tкоторый\tADJF\tnumber=plur|case=acc|adj_form=full|animacy=anim\n\
             которым\tкоторый\tADJF\tnumber=plur|case=dat|adj_form=full\n\
             не\tне\tPRCL\t\n\
             достиг\tдостичь\tVERB\tVERB|tran|number=sing|gender=masc|tense=past|mood=ind\n\
             ждал\tждать\tVERB\tVERB|tran|number=sing|gender=masc|tense=past|mood=ind\n\
             проверил\tпроверить\tVERB\tVERB|tran|number=sing|gender=masc|tense=past|mood=ind\n\
             проверяют\tпроверять\tVERB\tVERB|tran|number=plur|person=3|tense=pres|mood=ind\n\
             помогает\tпомогать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             работают\tработать\tVERB\tVERB|intr|number=plur|person=3|tense=pres|mood=ind\n",
        )
    }

    #[test]
    fn relative_verb_role_preserves_genitive_against_transitivity() {
        use crate::morph::Case;
        use RelativePronounClauseRole::{GovernedObject, Unresolved};
        let morph = role_contrasts();
        for (text, role) in [
            (
                "Пределы, которых инженер достиг",
                GovernedObject(Case::Genitive),
            ),
            (
                "Пределы, которых достиг инженер",
                GovernedObject(Case::Genitive),
            ),
            ("Студенты, которых инженер ждал", Unresolved),
            ("Модели, которых инженер не проверил", Unresolved),
        ] {
            let facts = LinguisticFactStore::new(text, &morph);
            let clause = facts.relative_clauses().first().expect(text);
            assert_eq!(clause.relative_role, role, "{text}");
            assert!(
                clause
                    .relative_pronoun
                    .analyses
                    .iter()
                    .any(|a| a.features.case == Some(Case::Genitive)),
                "{text}"
            );
            assert!(
                !facts
                    .disambiguation()
                    .eliminations
                    .iter()
                    .any(|e| e.form == "которых"),
                "{text}"
            );
        }
    }

    #[test]
    fn relative_role_requires_an_independent_subject_not_an_object_homonym() {
        use crate::morph::Case;
        use RelativePronounClauseRole::{DirectObject, GovernedObject, Subject, Unresolved};
        let morph = role_contrasts();
        for (text, role, expected) in [
            (
                "Студенты, которые проверяют модели",
                Unresolved,
                vec![Case::Nominative, Case::Accusative],
            ),
            (
                "Модели, которые проверяют студенты",
                DirectObject,
                vec![Case::Accusative],
            ),
            (
                "Студенты, которых инженер проверил",
                DirectObject,
                vec![Case::Accusative],
            ),
            (
                "Студенты, которые работают",
                Subject,
                vec![Case::Nominative],
            ),
            (
                "Студенты, которым инженер помогает",
                GovernedObject(Case::Dative),
                vec![Case::Dative],
            ),
        ] {
            let facts = LinguisticFactStore::new(text, &morph);
            let clause = facts.relative_clauses().first().expect(text);
            assert_eq!(clause.relative_role, role, "{text}");
            let cases = clause
                .relative_pronoun
                .analyses
                .iter()
                .filter_map(|a| a.features.case)
                .collect::<BTreeSet<_>>();
            assert_eq!(cases, expected.into_iter().collect(), "{text}");
        }
    }

    #[test]
    fn relative_projection_cannot_borrow_a_predicate_or_subject_from_another_paragraph() {
        let morph = role_contrasts();
        for text in [
            "Студенты, которых\n\nинженер проверил",
            "Студенты, которых проверил\r\n\r\nинженер",
        ] {
            let facts = LinguisticFactStore::new(text, &morph);
            assert!(
                !facts
                    .disambiguation()
                    .eliminations
                    .iter()
                    .any(|e| e.form == "которых"),
                "{text}"
            );
            assert!(
                facts.relative_clauses().iter().all(|clause| {
                    clause.relative_role == RelativePronounClauseRole::Unresolved
                }),
                "{text}"
            );
        }
    }

    #[test]
    fn relative_genitive_survives_a_fronted_nominal_without_becoming_a_verbal_object() {
        use crate::morph::Case;
        let morph = role_contrasts();
        for (text, supported) in [
            ("Сервер и клиент, код которых инженер проверил", true),
            ("Сервер и клиент, код которых проверил инженер", true),
            ("Сервер и клиент, разработчикам которых инженер помогает", true),
            ("Сервер и клиент, фрагментХ которых инженер проверил", false),
        ] {
            let facts = LinguisticFactStore::new(text, &morph);
            let index = facts
                .tokens()
                .iter()
                .position(|t| t.text == "которых")
                .unwrap();
            let readings = |i| {
                facts
                    .ambiguity()
                    .analyses_for_token(crate::analysis::TokenIndex::new(i))
            };
            let cases = readings(index)
                .iter()
                .filter_map(|a| a.features.case)
                .collect::<BTreeSet<_>>();
            assert!(cases.contains(&Case::Genitive), "{text}: {cases:?}");
            assert!(cases.contains(&Case::Accusative), "{text}: {cases:?}");
            assert_eq!(
                facts.fronted_relative_witness(index).is_some(),
                supported,
                "{text}"
            );
            let predicate =
                bounded_relative_predicate(facts.tokens(), index, readings).expect(text);
            assert_eq!(
                infer_relative_pronoun_clause_role(
                    facts.tokens(),
                    facts.ambiguity(),
                    index,
                    predicate,
                    readings(predicate)
                ),
                RelativePronounClauseRole::Unresolved,
                "{text}"
            );
            assert!(
                !facts
                    .disambiguation()
                    .eliminations
                    .iter()
                    .any(|e| e.form == "которых"),
                "{text}"
            );
        }
    }

    #[test]
    fn relative_genitive_cannot_prune_a_following_subject_via_modifier_agreement() {
        use crate::morph::{Case, Number};
        let morph = role_contrasts();
        let text = "Система, код которой модели используют";
        let facts = LinguisticFactStore::new(text, &morph);
        let models = facts
            .ambiguity()
            .token_ambiguities()
            .iter()
            .find(|t| t.token.text == "модели")
            .unwrap();
        assert!(models.analyses.iter().any(|a| {
            a.features.case == Some(Case::Nominative) && a.features.number == Some(Number::Plural)
        }));
        assert!(
            !facts
                .disambiguation()
                .eliminations
                .iter()
                .any(|e| e.constraint == DisambiguationConstraint::ModifierHeadAgreement)
        );
    }

    #[test]
    fn relative_technical_object_homonym_does_not_establish_a_human_subject() {
        use RelativePronounClauseRole::{DirectObject, Unresolved};
        let morph = role_contrasts();
        for (text, role) in [
            ("Система, которая использует оператор", Unresolved),
            ("Система, которая использует инженер", DirectObject),
        ] {
            let facts = LinguisticFactStore::new(text, &morph);
            let clause = facts.relative_clauses().first().expect(text);
            assert_eq!(clause.relative_role, role, "{text}");
        }
    }
}
