#[cfg(test)]
mod relative_coordination_tests {
    use crate::analysis::AnalysisContext;
    use crate::morph::MorphLexicon;

    #[test]
    fn followup_relative_branch_predicate_is_not_inferred_as_main_predicate() {
        let morph = MorphLexicon::parse_tsv(
            "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             которая\tкоторый\tADJF\tgender=fem|number=sing|case=nom\n\
             которую\tкоторый\tADJF\tgender=fem|number=sing|case=acc|animacy=inan\n\
             работает\tработать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             обновляет\tобновлять\tVERB\tVERB|tran|number=sing|person=3|tense=pres|mood=ind\n\
             оператор\tоператор\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             запускается\tзапускаться\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );
        let analysis = AnalysisContext::new(
            "Система, которая работает и которую обновляет оператор, запускается",
            &morph,
        );
        let relative = analysis.fact_store().relative_clauses();
        assert_eq!(relative.len(), 1);
        assert_eq!(
            relative[0].main_predicate.as_ref().map(|term| term.token.text),
            Some("запускается")
        );
        assert!(relative[0].explicit_closing_comma);
        assert!(relative[0].closing_gap.is_none());
    }
}
