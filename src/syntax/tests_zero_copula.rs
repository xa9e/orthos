#[cfg(test)]
mod zero_copula_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    fn lexicon() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "москва\tмосква\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan|Name\n\
             столица\tстолица\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             россии\tроссия\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan|Name\n\
             я\tя\tNPRO\tnumber=sing|case=nom|person=1\n\
             знаю\tзнать\tVERB\ttran|number=sing|person=1|tense=pres|mood=ind|verb_form=finite\n\
             иван\tиван\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Name\n\
             инженер\tинженер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             развивается\tразвиваться\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             центр\tцентр\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             это\tэто\tPRON\tgender=neut|number=sing|case=nom\n\
             это\tэтот\tADJ\tgender=neut|number=sing|case=nom|adj_form=full|degree=pos|Apro\n\
             ошибка\tошибка\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             решение\tрешение\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n\
             работает\tработать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n",
        )
    }

    #[test]
    fn missing_dash_nominal_clause_becomes_actionable_zero_copula_core() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Москва столица России.", &morph);
        let core = facts
            .zero_copula_nominal_cores()
            .first()
            .expect("zero-copula nominal core");

        assert_eq!(core.subject.token.text, "Москва");
        assert_eq!(core.predicate.token.text, "столица");
        assert_eq!(core.clause_start, ZeroCopulaClauseStart::SentenceInitial);
        assert_eq!(core.separator_kind, ZeroCopulaSeparatorKind::MissingDash);
        assert!(core.requires_dash());
        assert!(core.is_actionable());

        let predicate = facts
            .predicate_cores()
            .iter()
            .find(|predicate| predicate.predicate.token.text == "столица")
            .expect("projected nominal predicate core");
        assert_eq!(predicate.predicate_kind, ClausePredicateKind::Nominal);
        assert_eq!(predicate.source, PredicateCoreSource::ZeroCopulaNominal);
        let clause = facts
            .clause_cores()
            .iter()
            .find(|clause| clause.predicate.token.text == "столица")
            .expect("projected zero-copula clause core");
        assert_eq!(clause.subject.token.text, "Москва");
        assert_eq!(clause.source, ClauseCoreSource::ZeroCopulaNominal);
    }

    #[test]
    fn existing_dash_is_recorded_without_missing_dash_state() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Москва — столица России.", &morph);
        let core = facts
            .zero_copula_nominal_cores()
            .first()
            .expect("zero-copula nominal core with dash");

        assert_eq!(core.separator_kind, ZeroCopulaSeparatorKind::Dash);
        assert!(!core.requires_dash());
        assert!(core.is_actionable());
    }

    #[test]
    fn nominal_predicate_after_subordinator_enters_clause_dependency_graph() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new(
            "Я знаю что Москва столица России.",
            &morph,
        );
        let core = facts
            .zero_copula_nominal_cores()
            .first()
            .expect("subordinate zero-copula core");
        assert_eq!(core.clause_start, ZeroCopulaClauseStart::AfterSubordinator);
        assert!(core.is_actionable());

        let link = facts
            .clause_dependency_graph()
            .links()
            .iter()
            .find(|link| link.marker.canonical == "что")
            .expect("subordinate dependency link");
        assert_eq!(link.resolution, ClauseDependencyResolution::Direct);
        assert_eq!(link.parent_predicate.as_ref().unwrap().token.text, "знаю");
        assert_eq!(
            link.dependent_predicate.as_ref().unwrap().token.text,
            "столица"
        );
        assert!(link.is_actionable());

        let hierarchy = facts.clause_dependency_graph().hierarchy();
        let capital = hierarchy
            .nodes()
            .iter()
            .find(|node| node.predicate.token.text == "столица")
            .expect("nominal predicate hierarchy node");
        assert_eq!(capital.depth, Some(1));
    }

    #[test]
    fn animate_proper_subject_is_not_promoted_by_seed_model() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Иван инженер.", &morph);
        assert!(facts.zero_copula_nominal_cores().is_empty());
        assert!(facts
            .predicate_cores()
            .iter()
            .all(|core| core.source != PredicateCoreSource::ZeroCopulaNominal));
    }

    #[test]
    fn lexical_predicate_after_nominal_pair_blocks_zero_copula_projection() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Москва столица развивается.", &morph);
        let core = facts
            .zero_copula_nominal_cores()
            .first()
            .expect("blocked zero-copula candidate");

        assert!(core
            .blockers
            .contains(&ZeroCopulaNominalBlocker::AdditionalPredicate));
        assert!(!core.is_actionable());
        assert!(facts
            .predicate_cores()
            .iter()
            .all(|predicate| predicate.predicate.token.text != "столица"));
    }

    #[test]
    fn coordinated_nominal_tail_is_left_for_future_structure_model() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Москва столица и центр.", &morph);
        let core = facts
            .zero_copula_nominal_cores()
            .first()
            .expect("blocked coordinated nominal core");

        assert!(core
            .blockers
            .contains(&ZeroCopulaNominalBlocker::ComplexCoordination));
        assert!(!core.is_actionable());
    }

    #[test]
    fn demonstrative_pronoun_nominal_predication_is_actionable_without_required_dash() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Это ошибка.", &morph);
        let core = facts
            .zero_copula_nominal_cores()
            .first()
            .expect("demonstrative zero-copula core");

        assert_eq!(
            core.evidence,
            ZeroCopulaNominalEvidence::DemonstrativePronounSubjectCommonNominativePredicate
        );
        assert_eq!(core.dash_policy, ZeroCopulaDashPolicy::NotRequired);
        assert_eq!(core.separator_kind, ZeroCopulaSeparatorKind::MissingDash);
        assert!(core.is_actionable());
        assert!(!core.requires_dash());
        assert!(facts.predicate_cores().iter().any(|predicate| {
            predicate.predicate.token.text == "ошибка"
                && predicate.predicate_kind == ClausePredicateKind::Nominal
                && predicate.source == PredicateCoreSource::ZeroCopulaNominal
        }));
        let clause = facts
            .clause_cores()
            .iter()
            .find(|clause| clause.predicate.token.text == "ошибка")
            .expect("projected zero-copula clause core");
        assert_eq!(clause.subject.token.text, "Это");
        assert_eq!(clause.predicate_kind, ClausePredicateKind::Nominal);
        assert_eq!(clause.source, ClauseCoreSource::ZeroCopulaNominal);
        assert!(clause.is_actionable());
    }

    #[test]
    fn demonstrative_nominal_predication_accepts_emphatic_dash_without_requiring_it() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Это — ошибка.", &morph);
        let core = facts
            .zero_copula_nominal_cores()
            .first()
            .expect("demonstrative zero-copula core with dash");

        assert_eq!(core.dash_policy, ZeroCopulaDashPolicy::NotRequired);
        assert_eq!(core.separator_kind, ZeroCopulaSeparatorKind::Dash);
        assert!(core.is_actionable());
        assert!(!core.requires_dash());
    }

    #[test]
    fn subordinate_demonstrative_nominal_predicate_enters_dependency_hierarchy() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Я знаю что это ошибка.", &morph);
        let link = facts
            .clause_dependency_graph()
            .links()
            .iter()
            .find(|link| link.marker.canonical == "что")
            .expect("subordinate dependency");

        assert_eq!(link.parent_predicate.as_ref().unwrap().token.text, "знаю");
        assert_eq!(link.dependent_predicate.as_ref().unwrap().token.text, "ошибка");
        assert!(link.is_actionable());
        let node = facts
            .clause_dependency_graph()
            .hierarchy()
            .nodes()
            .iter()
            .find(|node| node.predicate.token.text == "ошибка")
            .expect("nominal predicate hierarchy node");
        assert_eq!(node.depth, Some(1));
    }

    #[test]
    fn demonstrative_modifier_before_lexical_predicate_is_not_projected_as_nominal_predicate() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Это решение работает.", &morph);
        let candidate = facts
            .zero_copula_nominal_cores()
            .first()
            .expect("blocked demonstrative zero-copula candidate");

        assert!(candidate
            .blockers
            .contains(&ZeroCopulaNominalBlocker::AdditionalPredicate));
        assert!(!candidate.is_actionable());
        assert!(facts.predicate_cores().iter().all(|predicate| {
            predicate.predicate.token.text != "решение"
                || predicate.source != PredicateCoreSource::ZeroCopulaNominal
        }));
    }

}
