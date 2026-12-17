#[cfg(test)]
mod adjective_government_subject_guard_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    fn lexicon() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "доступны\tдоступный\tADJ\tnumber=plur|adj_form=short|degree=pos\n\
             оба\tоба\tNUMR\tgender=masc|case=nom\n\
             предикативных\tпредикативный\tADJ\tnumber=plur|case=gen|adj_form=full|degree=pos\n\
             центра\tцентр\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
             клиенту\tклиент\tNOUN\tgender=masc|number=sing|case=dat|animacy=anim\n",
        )
    }

    #[test]
    fn free_time_phrases_block_only_direct_government_conflicts() {
        let lex = MorphLexicon::parse_tsv(
            "доступны\tдоступный\tADJ\tnumber=plur|adj_form=short|degree=pos\n\
             готов\tготовый\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             к\tк\tPREP\tindecl\n\
             ранней\tранний\tADJ\tgender=fem|number=sing|case=ins|adj_form=full\n\
             весной\tвесна\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n\
             клиентом\tклиент\tNOUN\tgender=masc|number=sing|case=ins|animacy=anim\n",
        );
        for (text, adjunct) in [
            ("доступны весной", true),
            ("доступны ранней весной", true),
            ("готов к весной", false),
            ("доступны клиентом", false),
        ] {
            let facts = LinguisticFactStore::new(text, &lex);
            let candidate = facts.government_frames().iter()
                .find(|frame| frame.kind == GovernmentFrameKind::Adjective)
                .expect("expected typed adjective frame");
            assert_eq!(candidate.is_conflict(), !adjunct, "{text}: {candidate:?}");
            assert_eq!(
                candidate.blockers.contains(&SuppressionReason::CompetingAdjunctRole),
                adjunct,
                "{text}: {candidate:?}"
            );
        }
    }

    #[test]
    fn plural_short_adjective_does_not_treat_postposed_both_group_as_dative_complement() {
        let facts = LinguisticFactStore::new("доступны оба предикативных центра", &lexicon());
        let frame = facts
            .government_frames()
            .iter()
            .find(|frame| {
                frame.kind == GovernmentFrameKind::Adjective
                    && frame.governor.token.text == "доступны"
            })
            .expect("adjective government candidate");

        assert!(frame
            .blockers
            .contains(&SuppressionReason::CompetingSubjectRole));
        assert!(!frame.is_conflict());
    }

    #[test]
    fn genuine_dative_complement_remains_available_to_adjective_government() {
        let facts = LinguisticFactStore::new("доступны клиенту", &lexicon());
        let frame = facts
            .government_frames()
            .iter()
            .find(|frame| {
                frame.kind == GovernmentFrameKind::Adjective
                    && frame.governor.token.text == "доступны"
            })
            .expect("adjective government frame");

        assert!(!frame
            .blockers
            .contains(&SuppressionReason::CompetingSubjectRole));
        assert!(!frame.is_conflict());
    }
}
