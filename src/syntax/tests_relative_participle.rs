#[cfg(test)]
mod relative_participle_language_model_tests {
    use super::*;
    use crate::morph::{AgreementFeatureKind, FeatureUnificationStatus, MorphCompatibility, MorphLexicon};

    #[test]
    fn relative_pronoun_unification_ignores_case_and_checks_singular_gender() {
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которой\tкоторый\tADJF\tgender=fem|number=sing|case=prep\n\
             котором\tкоторый\tADJF\tgender=masc|number=sing|case=prep\n",
        );
        let compatible = crate::morph::relative_pronoun_antecedent_feature_unification(
            &morph.analyze("книга"),
            &morph.analyze("которой"),
        );
        assert_eq!(compatible.compatibility(), MorphCompatibility::Compatible);
        assert!(!compatible.steps.iter().any(|step| step.feature == AgreementFeatureKind::Case));

        let conflict = crate::morph::relative_pronoun_antecedent_feature_unification(
            &morph.analyze("книга"),
            &morph.analyze("котором"),
        );
        assert_eq!(conflict.compatibility(), MorphCompatibility::Incompatible);
        assert!(conflict.steps.iter().any(|step| {
            step.feature == AgreementFeatureKind::Gender
                && step.status == FeatureUnificationStatus::Conflict
        }));
    }

    #[test]
    fn relative_pronoun_unification_does_not_require_gender_in_shared_plural() {
        let morph = MorphLexicon::parse_tsv(
            "документы\tдокумент\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n\
             которые\tкоторый\tADJF\tgender=fem|number=plur|case=nom\n",
        );
        let check = crate::morph::relative_pronoun_antecedent_feature_unification(
            &morph.analyze("документы"),
            &morph.analyze("которые"),
        );
        assert_eq!(check.compatibility(), MorphCompatibility::Compatible);
    }

    #[test]
    fn intransitive_relative_clause_projects_ambiguous_pronoun_to_nominative() {
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=nom\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=acc|animacy=inan\n\
             работает\tработать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );
        let tokens = tokenize("Система, который работает");
        let facts = LinguisticFactStore::from_tokens(
            "Система, который работает",
            &tokens,
            &morph,
        );
        assert!(facts.disambiguation().eliminations.iter().any(|item| {
            item.constraint == DisambiguationConstraint::RelativePronounSubjectProjection
                && item.form == "который"
        }));
        let edge = facts
            .agreement_graph()
            .conflicts_by_kind(AgreementGraphEdgeKind::RelativePronounAntecedent)
            .next()
            .expect("relative agreement conflict");
        assert_eq!(edge.left.token.text, "который");
        assert_eq!(edge.right.token.text, "Система");
        assert!(edge.left.analyses.iter().all(|analysis| {
            analysis.features.case == Some(crate::morph::Case::Nominative)
        }));
    }

    #[test]
    fn transitive_relative_clause_keeps_subject_object_case_ambiguity() {
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=nom\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=acc|animacy=inan\n\
             использует\tиспользовать\tVERB\tVERB|tran|number=sing|person=3|tense=pres|mood=ind\n",
        );
        let tokens = tokenize("Система, который использует");
        let facts = LinguisticFactStore::from_tokens(
            "Система, который использует",
            &tokens,
            &morph,
        );
        assert!(!facts.disambiguation().eliminations.iter().any(|item| {
            item.constraint == DisambiguationConstraint::RelativePronounSubjectProjection
        }));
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
    }

    #[test]
    fn postpositive_participle_and_relative_clause_become_typed_constructions() {
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             прочитанный\tпрочитать\tPRTF\tPRTF|gender=masc|number=sing|case=nom|tense=past|voice=pass\n\
             который\tкоторый\tADJF\tgender=masc|number=sing|case=nom\n\
             работает\tработать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );
        let participle = LinguisticFactStore::new("Книга, прочитанный вчера", &morph);
        assert!(participle.agreement_graph().conflicts_by_kind(
            AgreementGraphEdgeKind::PostpositiveParticipleHead,
        ).next().is_some());
        assert!(participle.constructions().iter().any(|construction| {
            construction.kind == ConstructionPatternKind::ModifierHead
        }));

        let relative = LinguisticFactStore::new("Книга, который работает", &morph);
        assert!(relative.constructions().iter().any(|construction| {
            construction.kind == ConstructionPatternKind::RelativeClause
        }));
    }
    #[test]
    fn relative_clause_model_infers_missing_closing_boundary_before_main_predicate() {
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которая\tкоторый\tADJF\tgender=fem|number=sing|case=nom\n\
             работает\tработать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             стабильно\tстабильно\tADVB\t\n\
             готова\tготовый\tADJS\tADJS|gender=fem|number=sing\n",
        );
        let facts = LinguisticFactStore::new("Система, которая работает стабильно готова", &morph);
        let clause = facts.relative_clauses().first().expect("relative clause");
        assert_eq!(clause.predicate.token.text, "работает");
        assert_eq!(clause.main_predicate.as_ref().map(|term| term.token.text), Some("готова"));
        assert!(!clause.explicit_closing_comma);
        assert!(clause.closing_gap.is_some());
        assert!(clause.is_actionable());
    }

    #[test]
    fn relative_clause_model_recognizes_explicit_closing_comma() {
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которая\tкоторый\tADJF\tgender=fem|number=sing|case=nom\n\
             работает\tработать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             готова\tготовый\tADJS\tADJS|gender=fem|number=sing\n",
        );
        let facts = LinguisticFactStore::new("Система, которая работает, готова", &morph);
        let clause = facts.relative_clauses().first().expect("relative clause");
        assert!(clause.explicit_closing_comma);
        assert!(clause.closing_gap.is_none());
    }

    #[test]
    fn coordinated_relative_predicate_is_not_mistaken_for_main_clause() {
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которая\tкоторый\tADJF\tgender=fem|number=sing|case=nom\n\
             работает\tработать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             и\tи\tCONJ\t\n\
             обновляется\tобновляться\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );
        let facts = LinguisticFactStore::new("Система, которая работает и обновляется", &morph);
        let clause = facts.relative_clauses().first().expect("relative clause");
        assert!(clause.main_predicate.is_none());
        assert!(clause.closing_gap.is_none());
    }

    #[test]
    fn relative_clause_with_internal_postposed_subject_suppresses_cross_clause_agreement() {
        let morph = MorphLexicon::parse_tsv(
            "документы\tдокумент\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n\
             документы\tдокумент\tNOUN\tgender=masc|number=plur|case=acc|animacy=inan\n\
             которые\tкоторый\tADJF\tnumber=plur|case=nom\n\
             которые\tкоторый\tADJF\tnumber=plur|case=acc|animacy=inan\n\
             подготовила\tподготовить\tVERB\tVERB|tran|gender=fem|number=sing|tense=past|mood=ind\n\
             команда\tкоманда\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             готовы\tготовый\tADJS\tADJS|number=plur\n",
        );
        let facts = LinguisticFactStore::new(
            "Документы, которые подготовила команда готовы",
            &morph,
        );
        let clause = facts.relative_clauses().first().expect("relative clause");
        assert_eq!(clause.main_predicate.as_ref().map(|term| term.token.text), Some("готовы"));
        assert!(clause.closing_gap.is_some());
        assert!(!facts.agreement_graph().conflicts().any(|edge| {
            edge.left.token.text == "команда" && edge.right.token.text == "готовы"
        }));
        let suppressed = facts
            .agreement_graph()
            .edges()
            .iter()
            .find(|edge| edge.left.token.text == "команда" && edge.right.token.text == "готовы")
            .expect("suppressed cross-clause edge");
        assert!(suppressed.blockers.contains(&SuppressionReason::ClauseBoundary));
    }

    #[test]
    fn participle_head_resolution_skips_genitive_tail_and_uses_nominal_head() {
        let morph = MorphLexicon::parse_tsv(
            "рамка\tрамка\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             глагольного\tглагольный\tADJF\tADJF|gender=neut|number=sing|case=gen\n\
             управления\tуправление\tNOUN\tgender=neut|number=sing|case=gen|animacy=inan\n\
             пересекающая\tпересекать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|tense=pres\n",
        );
        let facts = LinguisticFactStore::new(
            "Рамка глагольного управления, пересекающая вчера",
            &morph,
        );
        let relation = facts
            .morphosyntax()
            .relations_by_kind(MorphosyntacticRelationKind::PostpositiveParticipleAgreement)
            .next()
            .expect("postpositive participle relation");
        assert_eq!(relation.governor.token.text, "пересекающая");
        assert_eq!(relation.dependent.token.text, "Рамка");
        assert_eq!(relation.constraint.compatibility(), MorphCompatibility::Compatible);
    }

    #[test]
    fn relative_head_resolution_skips_genitive_tail_before_comma() {
        let morph = MorphLexicon::parse_tsv(
            "зависимостями\tзависимость\tNOUN\tnumber=plur|case=ins|animacy=inan\n\
             кода\tкод\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
             которые\tкоторый\tADJF\tnumber=plur|case=nom\n",
        );
        let facts = LinguisticFactStore::new("зависимостями кода, которые", &morph);
        let relation = facts
            .morphosyntax()
            .relations_by_kind(MorphosyntacticRelationKind::RelativePronounAntecedentAgreement)
            .next()
            .expect("relative relation");
        assert_eq!(relation.governor.token.text, "зависимостями");
        assert_eq!(relation.dependent.token.text, "которые");
        assert_eq!(relation.constraint.compatibility(), MorphCompatibility::Compatible);
    }

    #[test]
    fn complex_relative_fronting_is_not_misread_as_nearest_noun_antecedent() {
        let morph = MorphLexicon::parse_tsv(
            "исправления\tисправление\tNOUN\tnumber=plur|case=acc|animacy=inan\n\
             безопасность\tбезопасность\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которых\tкоторый\tADJF\tnumber=plur|case=gen\n",
        );
        let facts = LinguisticFactStore::new("исправления, безопасность которых", &morph);
        assert!(
            facts
                .morphosyntax()
                .relations_by_kind(MorphosyntacticRelationKind::RelativePronounAntecedentAgreement)
                .next()
                .is_none()
        );
    }

}
