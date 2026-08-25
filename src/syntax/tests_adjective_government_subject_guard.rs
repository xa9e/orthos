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
