#[cfg(test)]
mod verb_government_recipient_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    #[test]
    fn dative_recipient_before_modeled_content_complement_blocks_direct_object_conflict() {
        let lexicon = MorphLexicon::parse_tsv(
            "читать\tчитать\tVERB\tverb_form=infinitive|aspect=impf\n\
             другу\tдруг\tNOUN\tgender=masc|number=sing|case=dat|animacy=anim\n\
             книге\tкнига\tNOUN\tgender=fem|number=sing|case=dat|animacy=inan\n\
             про\tпро\tPREP\t\n\
             мальчика\tмальчик\tNOUN\tgender=masc|number=sing|case=acc|animacy=anim\n\
             мальчику\tмальчик\tNOUN\tgender=masc|number=sing|case=dat|animacy=anim\n",
        );

        let facts = LinguisticFactStore::new("читать другу про мальчика", &lexicon);
        let recipient_frame = facts
            .government_frames()
            .iter()
            .find(|frame| {
                frame.kind == GovernmentFrameKind::Verb
                    && frame.source == GovernmentFrameSource::VerbValencySeed
                    && frame.governor.token.text == "читать"
                    && frame.dependent.token.text == "другу"
            })
            .expect("direct frame for recipient candidate");
        assert!(recipient_frame
            .blockers
            .contains(&SuppressionReason::CompetingRecipientRole));
        assert!(!recipient_frame.is_conflict());
        let content_frame = facts
            .government_frames()
            .iter()
            .find(|frame| {
                frame.kind == GovernmentFrameKind::Verb
                    && frame.source == GovernmentFrameSource::VerbPrepositionalValencySeed
                    && frame.governor.token.text == "читать"
                    && frame.dependent.token.text == "мальчика"
            })
            .expect("prepositional content frame after recipient");
        assert_eq!(
            content_frame.compatibility,
            crate::morph::MorphCompatibility::Compatible
        );
        let model_ref = content_frame.model_ref.as_ref().expect("model reference");
        assert_eq!(model_ref.lemma(), "читать");
        assert_eq!(model_ref.preposition(), Some("про"));
        assert_eq!(
            model_ref.source_id().map(|source| source.as_str()),
            Some("project.verb_government_seed")
        );

        for text in ["читать книге про мальчика", "читать другу"] {
            let facts = LinguisticFactStore::new(text, &lexicon);
            assert!(
                facts.government_frames().iter().any(|frame| {
                    frame.kind == GovernmentFrameKind::Verb
                        && frame.source == GovernmentFrameSource::VerbValencySeed
                        && frame.governor.token.text == "читать"
                        && frame.is_conflict()
                }),
                "{text}"
            );
        }

        let facts = LinguisticFactStore::new("читать другу про мальчику", &lexicon);
        let recipient_frame = facts
            .government_frames()
            .iter()
            .find(|frame| {
                frame.kind == GovernmentFrameKind::Verb
                    && frame.source == GovernmentFrameSource::VerbValencySeed
                    && frame.dependent.token.text == "другу"
            })
            .expect("recipient candidate remains visible in debug facts");
        assert!(recipient_frame
            .blockers
            .contains(&SuppressionReason::CompetingRecipientRole));
        assert!(!recipient_frame.is_conflict());
        let bad_content_frame = facts
            .government_frames()
            .iter()
            .find(|frame| {
                frame.kind == GovernmentFrameKind::Verb
                    && frame.source == GovernmentFrameSource::VerbPrepositionalValencySeed
                    && frame.dependent.token.text == "мальчику"
            })
            .expect("invalid prepositional content frame after recipient");
        assert!(bad_content_frame.is_conflict());
        assert_eq!(
            bad_content_frame.expected_cases,
            vec![crate::morph::Case::Accusative]
        );
    }

    #[test]
    fn direct_object_before_prepositional_phrase_is_not_skipped_as_recipient() {
        let lexicon = MorphLexicon::parse_tsv(
            "читать\tчитать\tVERB\tverb_form=infinitive|aspect=impf\n\
             книгу\tкнига\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             про\tпро\tPREP\t\n\
             мальчику\tмальчик\tNOUN\tgender=masc|number=sing|case=dat|animacy=anim\n",
        );
        let facts = LinguisticFactStore::new("читать книгу про мальчику", &lexicon);

        assert!(facts.government_frames().iter().any(|frame| {
            frame.kind == GovernmentFrameKind::Verb
                && frame.source == GovernmentFrameSource::VerbValencySeed
                && frame.dependent.token.text == "книгу"
                && frame.compatibility == crate::morph::MorphCompatibility::Compatible
        }));
        assert!(facts.government_frames().iter().all(|frame| {
            !(frame.kind == GovernmentFrameKind::Verb
                && frame.source == GovernmentFrameSource::VerbPrepositionalValencySeed
                && frame.dependent.token.text == "мальчику")
        }));
    }

}
