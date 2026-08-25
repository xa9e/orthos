#[cfg(test)]
mod clause_dependency_refinement_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    #[test]
    fn nested_when_is_upgraded_only_after_actionable_junction_proves_parent() {
        let morph = MorphLexicon::parse_tsv(
            "я\tя\tNPRO\tnumber=sing|case=nom|person=1\n\
             знаю\tзнать\tVERB\ttran|number=sing|person=1|tense=pres|mood=ind|verb_form=finite\n\
             сеть\tсеть\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             сеть\tсеть\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             заработает\tзаработать\tVERB\tintr|number=sing|person=3|tense=futr|mood=ind|verb_form=finite\n\
             сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             ответит\tответить\tVERB\tintr|number=sing|person=3|tense=futr|mood=ind|verb_form=finite\n",
        );
        let facts = LinguisticFactStore::new(
            "Я знаю что, когда сеть заработает, сервис ответит.",
            &morph,
        );
        let graph = facts.clause_dependency_graph();
        let outer = graph
            .links()
            .iter()
            .find(|link| link.marker.canonical == "что")
            .expect("outer dependency");
        let inner = graph
            .links()
            .iter()
            .find(|link| link.marker.canonical == "когда")
            .expect("inner temporal dependency");

        assert_eq!(
            outer.resolution,
            ClauseDependencyResolution::NestedContinuation
        );
        assert_eq!(outer.parent_predicate.as_ref().unwrap().token.text, "знаю");
        assert_eq!(outer.dependent_predicate.as_ref().unwrap().token.text, "ответит");
        assert!(outer.is_actionable());

        assert_eq!(
            inner.resolution,
            ClauseDependencyResolution::NestedInitialDependent
        );
        assert_eq!(inner.parent_predicate.as_ref().unwrap().token.text, "ответит");
        assert_eq!(
            inner.dependent_predicate.as_ref().unwrap().token.text,
            "заработает"
        );
        assert!(!inner
            .blockers
            .contains(&ClauseDependencyBlocker::AmbiguousMarker));
        assert!(inner.confidence.is_actionable());
        assert!(inner.is_actionable());
        assert_eq!(outer.refinement_junction, inner.refinement_junction);
    }

    #[test]
    fn unresolved_nested_marker_without_closing_comma_is_not_refined() {
        let morph = MorphLexicon::demo();
        let facts = LinguisticFactStore::new(
            "Он сказал что если будет дождь то останется.",
            &morph,
        );
        let graph = facts.clause_dependency_graph();
        let outer = graph
            .links()
            .iter()
            .find(|link| link.marker.canonical == "что")
            .expect("outer dependency");
        let inner = graph
            .links()
            .iter()
            .find(|link| link.marker.canonical == "если")
            .expect("inner dependency");

        assert_eq!(outer.resolution, ClauseDependencyResolution::NestedRightContext);
        assert!(outer.refinement_junction.is_none());
        assert_eq!(inner.resolution, ClauseDependencyResolution::Unresolved);
        assert!(inner.refinement_junction.is_none());
        assert!(!inner.is_actionable());
    }
}
