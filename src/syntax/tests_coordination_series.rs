#[cfg(test)]
mod coordination_series_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    fn lexicon() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
             проверяет\tпроверять\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             читает\tчитать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             пишет\tписать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\n\
             пишут\tписать\tVERB\ttran|number=plur|person=3|tense=pres|mood=ind|verb_form=finite\n\
             читать\tчитать\tINFN\tverb_form=infinitive\n\
             писать\tписать\tINFN\tverb_form=infinitive\n\
             текст\tтекст\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             текст\tтекст\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
             правило\tправило\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n\
             правило\tправило\tNOUN\tgender=neut|number=sing|case=acc|animacy=inan\n\
             мама\tмама\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             папа\tпапа\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             пришли\tприйти\tVERB\tnumber=plur|tense=past|mood=ind|verb_form=finite\n\
             быстрый\tбыстрый\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             точный\tточный\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             анализатор\tанализатор\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             смех\tсмех\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             горе\tгоре\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n",
        )
    }

    #[test]
    fn governed_nominal_repeated_series_proves_missing_comma() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Он проверяет и текст и правило.", &morph);
        let series = facts
            .coordination_series()
            .first()
            .expect("repeated nominal series");

        assert_eq!(series.role, CoordinationSeriesRole::Nominal);
        assert_eq!(
            series.context_kind,
            Some(CoordinationSeriesContextKind::VerbGovernment)
        );
        assert_eq!(series.context_head.as_ref().unwrap().token.text, "проверяет");
        assert_eq!(series.governed_case, Some(crate::morph::Case::Accusative));
        assert_eq!(series.missing_comma_gaps.len(), 1);
        assert!(series.requires_comma());
    }

    #[test]
    fn punctuated_governed_series_preserves_existing_comma() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Он проверяет и текст, и правило.", &morph);
        let series = facts
            .coordination_series()
            .first()
            .expect("punctuated repeated series");

        assert!(series.is_actionable());
        assert!(series.missing_comma_gaps.is_empty());
        assert_eq!(series.existing_comma_spans.len(), 1);
        assert!(!series.requires_comma());
    }

    #[test]
    fn repeated_subject_series_requires_plural_predicate_context() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("И мама и папа пришли.", &morph);
        let series = facts
            .coordination_series()
            .first()
            .expect("repeated subject series");

        assert_eq!(
            series.context_kind,
            Some(CoordinationSeriesContextKind::SubjectPredicate)
        );
        assert_eq!(series.context_head.as_ref().unwrap().token.text, "пришли");
        assert!(series.requires_comma());
    }

    #[test]
    fn modifier_series_uses_following_nominal_head() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Это и быстрый и точный анализатор.", &morph);
        let series = facts
            .coordination_series()
            .first()
            .expect("repeated modifier series");

        assert_eq!(series.role, CoordinationSeriesRole::Modifier);
        assert_eq!(
            series.context_kind,
            Some(CoordinationSeriesContextKind::ModifierHead)
        );
        assert_eq!(series.context_head.as_ref().unwrap().token.text, "анализатор");
        assert!(series.requires_comma());
    }

    #[test]
    fn predicate_series_uses_shared_preposed_subject_context() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Он и читает и пишет.", &morph);
        let series = facts
            .coordination_series()
            .first()
            .expect("repeated predicate series");

        assert_eq!(series.role, CoordinationSeriesRole::Predicate);
        assert_eq!(
            series.context_kind,
            Some(CoordinationSeriesContextKind::SharedSubjectPredicates)
        );
        assert_eq!(series.context_head.as_ref().unwrap().token.text, "Он");
        assert!(series.requires_comma());
    }

    #[test]
    fn predicate_series_rejects_subject_number_conflict() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Он и читает и пишут.", &morph);
        let series = facts
            .coordination_series()
            .first()
            .expect("blocked predicate series");

        assert!(series
            .blockers
            .contains(&CoordinationSeriesBlocker::SubjectPredicateConflict));
        assert!(!series.is_actionable());
    }

    #[test]
    fn infinitive_repeated_series_has_no_finite_predicate_context() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("Он и читать и писать.", &morph);
        let series = facts
            .coordination_series()
            .first()
            .expect("blocked infinitive series");

        assert!(series
            .blockers
            .contains(&CoordinationSeriesBlocker::NonFinitePredicateMember));
        assert!(!series.is_actionable());
    }

    #[test]
    fn known_phraseological_pair_is_never_actionable() {
        let morph = lexicon();
        let facts = LinguisticFactStore::new("И смех и горе.", &morph);
        let series = facts
            .coordination_series()
            .first()
            .expect("phraseological series candidate");

        assert!(series
            .blockers
            .contains(&CoordinationSeriesBlocker::PhraseologicalPair));
        assert!(!series.is_actionable());
        assert!(!series.requires_comma());
    }
}
