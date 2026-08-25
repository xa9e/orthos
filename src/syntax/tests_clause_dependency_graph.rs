#[cfg(test)]
mod clause_dependency_graph_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    fn two_clause_lexicon() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "сеть\tсеть\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\\
             сеть\tсеть\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\\
             система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\\
             система\tсистема\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\\
             работает\tработать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\\
             отвечает\tотвечать\tVERB\tintr|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\\
             заработала\tзаработать\tVERB\tintr|gender=fem|number=sing|tense=past|mood=ind|verb_form=finite\n\\
             ожила\tожить\tVERB\tintr|gender=fem|number=sing|tense=past|mood=ind|verb_form=finite\n",
        )
    }

    #[test]
    fn clause_dependency_graph_resolves_simple_postposed_subordinate_clause() {
        let morph = MorphLexicon::parse_tsv(
            "он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
             ушёл\tуйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n\
             потому\tпотому\tADVB\t\n\
             что\tчто\tCONJ\t\n\
             устал\tустать\tVERB\tgender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n",
        );
        let facts = LinguisticFactStore::new("Он ушёл потому что устал.", &morph);
        let link = facts
            .clause_dependency_graph()
            .links()
            .iter()
            .find(|link| link.marker.canonical == "потому что")
            .expect("subordinate dependency link");

        assert_eq!(link.resolution, ClauseDependencyResolution::Direct);
        assert_eq!(link.order, ClauseDependencyOrder::ParentBeforeDependent);
        assert_eq!(link.parent_predicate.as_ref().unwrap().token.text, "ушёл");
        assert_eq!(link.dependent_predicate.as_ref().unwrap().token.text, "устал");
        assert!(link.is_actionable());
        assert!(link.proves_subordinate_boundary());
    }

    #[test]
    fn clause_dependency_graph_resolves_initial_subordinate_order() {
        let morph = two_clause_lexicon();
        let facts = LinguisticFactStore::new("Если сеть работает система отвечает.", &morph);
        let link = facts
            .clause_dependency_graph()
            .links()
            .iter()
            .find(|link| link.marker.canonical == "если")
            .expect("initial subordinate dependency link");

        assert_eq!(link.resolution, ClauseDependencyResolution::InitialDependent);
        assert_eq!(link.order, ClauseDependencyOrder::DependentBeforeParent);
        assert_eq!(link.dependent_predicate.as_ref().unwrap().token.text, "работает");
        assert_eq!(link.parent_predicate.as_ref().unwrap().token.text, "отвечает");
        assert!(link.is_actionable());
    }

    #[test]
    fn initial_when_becomes_strong_only_with_two_proven_predicate_centers() {
        let morph = two_clause_lexicon();
        let facts = LinguisticFactStore::new("Когда сеть работает система отвечает.", &morph);
        let link = facts
            .clause_dependency_graph()
            .links()
            .iter()
            .find(|link| link.marker.canonical == "когда")
            .expect("when dependency link");

        assert_eq!(link.confidence, SyntaxConfidence::Strong);
        assert!(link.is_actionable());

        let one_clause = LinguisticFactStore::new("Когда сеть работает?", &morph);
        let weak = one_clause
            .clause_dependency_graph()
            .links()
            .iter()
            .find(|link| link.marker.canonical == "когда")
            .expect("weak when link");
        assert!(!weak.is_actionable());
        assert!(weak.blockers.contains(&ClauseDependencyBlocker::AmbiguousMarker));
    }

    #[test]
    fn coordinated_subordinate_clause_inherits_shared_parent_predicate() {
        let morph = MorphLexicon::parse_tsv(
            "я\tя\tNPRO\tnumber=sing|case=nom|person=1\n\
             знаю\tзнать\tVERB\ttran|number=sing|person=1|tense=pres|mood=ind|verb_form=finite\n\
             что\tчто\tCONJ\t\n\
             он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
             придёт\tприйти\tVERB\tnumber=sing|person=3|tense=futr|mood=ind|verb_form=finite\n\
             и\tи\tCONJ\t\n\
             встреча\tвстреча\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             состоится\tсостояться\tVERB\tnumber=sing|person=3|tense=futr|mood=ind|verb_form=finite\n",
        );
        let facts = LinguisticFactStore::new(
            "Я знаю что он придёт и что встреча состоится.",
            &morph,
        );
        let links = facts
            .clause_dependency_graph()
            .links()
            .iter()
            .filter(|link| link.marker.canonical == "что")
            .collect::<Vec<_>>();

        assert_eq!(links.len(), 2);
        assert_eq!(links[0].resolution, ClauseDependencyResolution::Direct);
        assert_eq!(links[0].parent_predicate.as_ref().unwrap().token.text, "знаю");
        assert_eq!(links[0].dependent_predicate.as_ref().unwrap().token.text, "придёт");
        assert_eq!(links[1].resolution, ClauseDependencyResolution::CoordinatedDependent);
        assert_eq!(links[1].parent_predicate.as_ref().unwrap().token.text, "знаю");
        assert_eq!(links[1].dependent_predicate.as_ref().unwrap().token.text, "состоится");
        assert_eq!(
            links[1].coordination_conjunction.as_ref().unwrap().text,
            "и"
        );
        assert!(links[1].is_actionable());
    }

    #[test]
    fn clause_junction_distinguishes_separable_and_correlative_nesting() {
        let morph = MorphLexicon::parse_tsv(
            "он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
             сказал\tсказать\tVERB\ttran|gender=masc|number=sing|tense=past|mood=ind|verb_form=finite\n\
             будет\tбыть\tVERB\tnumber=sing|person=3|tense=futr|mood=ind|verb_form=finite\n\
             дождь\tдождь\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             встречу\tвстреча\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             перенесут\tперенести\tVERB\tnumber=plur|person=3|tense=futr|mood=ind|verb_form=finite\n\
             останется\tостаться\tVERB\tnumber=sing|person=3|tense=futr|mood=ind|verb_form=finite\n",
        );

        let separable = LinguisticFactStore::new(
            "Он сказал что если будет дождь, встречу перенесут.",
            &morph,
        );
        let junction = separable
            .clause_dependency_graph()
            .junctions()
            .first()
            .expect("separable clause junction");
        assert_eq!(
            junction.resolution,
            ClauseJunctionResolution::SeparableNestedClause
        );
        assert_eq!(junction.inner_predicate.as_ref().unwrap().token.text, "будет");
        assert_eq!(
            junction.continuation_predicate.as_ref().unwrap().token.text,
            "перенесут"
        );
        assert!(junction.opening_comma_span.is_none());
        assert!(junction.closing_comma_span.is_some());
        assert!(junction.correlative.is_none());
        assert!(junction.requires_opening_comma());

        let tight = LinguisticFactStore::new(
            "Он сказал что если будет дождь, то останется.",
            &morph,
        );
        let junction = tight
            .clause_dependency_graph()
            .junctions()
            .first()
            .expect("correlative clause junction");
        assert_eq!(junction.resolution, ClauseJunctionResolution::TightCorrelative);
        assert_eq!(junction.correlative.as_ref().unwrap().text, "то");
        assert!(!junction.requires_opening_comma());

        let punctuated = LinguisticFactStore::new(
            "Он сказал что, если будет дождь, встречу перенесут.",
            &morph,
        );
        let junction = punctuated
            .clause_dependency_graph()
            .junctions()
            .first()
            .expect("punctuated clause junction");
        assert_eq!(
            junction.resolution,
            ClauseJunctionResolution::SeparableNestedClause
        );
        assert!(junction.opening_comma_span.is_some());
        assert!(!junction.requires_opening_comma());
    }

    #[test]
    fn nested_subordinator_refines_to_actionable_dependency_tree() {
        let morph = MorphLexicon::demo();
        let facts = LinguisticFactStore::new(
            "Он сказал что если будет дождь, то останется.",
            &morph,
        );
        let graph = facts.clause_dependency_graph();
        let outer = graph
            .links()
            .iter()
            .find(|link| link.marker.canonical == "что")
            .expect("outer marker link");
        let inner = graph
            .links()
            .iter()
            .find(|link| link.marker.canonical == "если")
            .expect("inner marker link");

        assert_eq!(
            outer.resolution,
            ClauseDependencyResolution::NestedContinuation
        );
        assert_eq!(outer.parent_predicate.as_ref().unwrap().token.text, "сказал");
        assert_eq!(
            outer.dependent_predicate.as_ref().unwrap().token.text,
            "останется"
        );
        assert_eq!(outer.refinement_junction, Some(0));
        assert!(outer.proves_subordinate_boundary());
        assert!(outer.is_actionable());

        assert_eq!(
            inner.resolution,
            ClauseDependencyResolution::NestedInitialDependent
        );
        assert_eq!(inner.parent_predicate.as_ref().unwrap().token.text, "останется");
        assert_eq!(inner.dependent_predicate.as_ref().unwrap().token.text, "будет");
        assert_eq!(inner.order, ClauseDependencyOrder::DependentBeforeParent);
        assert_eq!(inner.refinement_junction, Some(0));
        assert!(!inner
            .blockers
            .contains(&ClauseDependencyBlocker::UnresolvedParentMarker));
        assert!(inner.proves_subordinate_boundary());
        assert!(inner.is_actionable());
    }

}
