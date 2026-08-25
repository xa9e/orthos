#[cfg(test)]
mod verb_government_negation_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    fn lexicon() -> MorphLexicon {
        MorphLexicon::parse_tsv(
            "не\tне\tPRCL\tindecl\n\
             проверил\tпроверить\tVERB\tgender=masc|number=sing|tense=past|mood=ind|aspect=perf\n\
             документов\tдокумент\tNOUN\tgender=masc|number=plur|case=gen|animacy=inan\n\
             документы\tдокумент\tNOUN\tgender=masc|number=plur|case=acc|animacy=inan\n",
        )
    }

    #[test]
    fn negated_accusative_governor_allows_genitive_direct_object_variant() {
        let lexicon = lexicon();
        let facts = LinguisticFactStore::new("не проверил документов", &lexicon);
        let frame = facts
            .government_frames()
            .iter()
            .find(|frame| {
                frame.kind == GovernmentFrameKind::Verb
                    && frame.governor.token.text == "проверил"
                    && frame.dependent.token.text == "документов"
            })
            .expect("negated direct-object frame");
        assert!(frame.expected_cases.contains(&crate::morph::Case::Accusative));
        assert!(frame.expected_cases.contains(&crate::morph::Case::Genitive));
        assert!(frame
            .dependent
            .analyses
            .iter()
            .any(|analysis| analysis.features.case == Some(crate::morph::Case::Genitive)));
        assert!(!frame.is_conflict());
    }

    #[test]
    fn affirmative_accusative_governor_still_rejects_genitive_object() {
        let lexicon = lexicon();
        let facts = LinguisticFactStore::new("проверил документов", &lexicon);
        let frame = facts
            .government_frames()
            .iter()
            .find(|frame| frame.governor.token.text == "проверил")
            .expect("affirmative direct-object frame");
        assert_eq!(frame.expected_cases, vec![crate::morph::Case::Accusative]);
        assert_eq!(frame.observed_cases, vec![crate::morph::Case::Genitive]);
        assert!(frame.is_conflict());
    }

    #[test]
    fn newline_between_negation_and_governor_does_not_license_genitive() {
        let lexicon = lexicon();
        let facts = LinguisticFactStore::new("не\nпроверил документов", &lexicon);
        let frame = facts
            .government_frames()
            .iter()
            .find(|frame| frame.governor.token.text == "проверил")
            .expect("frame after newline");
        assert_eq!(frame.expected_cases, vec![crate::morph::Case::Accusative]);
        assert!(frame.is_conflict());
    }
}
