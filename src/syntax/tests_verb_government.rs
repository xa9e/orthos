#[cfg(test)]
mod verb_government_syntax_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    #[test]
    fn government_frames_include_prepositional_verb_valency() {
        let lexicon = MorphLexicon::parse_tsv(
            "говорит\tговорить\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite|aspect=impf\n\
             задачу\tзадача\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n",
        );
        let facts = LinguisticFactStore::new("говорит о задачу", &lexicon);

        let frame = facts
            .government_frames()
            .iter()
            .find(|frame| {
                frame.kind == GovernmentFrameKind::Verb
                    && frame.source == GovernmentFrameSource::VerbPrepositionalValencySeed
                    && frame.governor.token.text == "говорит"
                    && frame.dependent.token.text == "задачу"
            })
            .expect("prepositional verb-government frame");

        assert_eq!(frame.expected_cases, vec![crate::morph::Case::Prepositional]);
        assert_eq!(frame.observed_cases, vec![crate::morph::Case::Accusative]);
        assert!(frame.is_conflict());
        let model_ref = frame.model_ref.as_ref().expect("model reference");
        assert_eq!(model_ref.lemma(), "говорить");
        assert_eq!(
            model_ref.complement_kind(),
            Some(crate::morph::VerbGovernmentComplementKind::PrepositionalObject)
        );
        assert_eq!(model_ref.preposition(), Some("о"));
        assert_eq!(
            model_ref.source_id().map(|source| source.as_str()),
            Some("project.verb_government_seed")
        );
    }

    #[test]
    fn verb_government_uses_lemma_for_direct_object_seed() {
        let lexicon = MorphLexicon::parse_tsv(
            "проверяет\tпроверять\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite|aspect=impf\n\
             проекту\tпроект\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n",
        );
        let facts = LinguisticFactStore::new("проверяет проекту", &lexicon);

        let frame = facts
            .government_frames()
            .iter()
            .find(|frame| {
                frame.kind == GovernmentFrameKind::Verb
                    && frame.source == GovernmentFrameSource::VerbValencySeed
                    && frame.governor.token.text == "проверяет"
                    && frame.dependent.token.text == "проекту"
            })
            .expect("direct verb-government frame");

        assert_eq!(frame.expected_cases, vec![crate::morph::Case::Accusative]);
        assert_eq!(frame.observed_cases, vec![crate::morph::Case::Dative]);
        assert!(frame.is_conflict());
        let model_ref = frame.model_ref.as_ref().expect("model reference");
        assert_eq!(model_ref.lemma(), "проверять");
        assert_eq!(
            model_ref.complement_kind(),
            Some(crate::morph::VerbGovernmentComplementKind::DirectObject)
        );
        assert_eq!(model_ref.preposition(), None);
    }

    #[test]
    fn verb_government_uses_maximal_role_plausible_nominal_groups() {
        let lexicon = MorphLexicon::parse_tsv(
            "проверить\tпроверить\tVERB\tverb_form=infinitive|aspect=perf\n\
             проверять\tпроверять\tVERB\tverb_form=infinitive|aspect=impf\n\
             это\tэто\tNPRO\tgender=neut|number=sing|case=acc\n\
             на\tна\tPREP\t\n\
             деле\tдело\tNOUN\tgender=neut|number=sing|case=prep\n\
             предмет\tпредмет\tNOUN\tgender=masc|number=sing|case=acc\n\
             экстремизма\tэкстремизм\tNOUN\tgender=masc|number=sing|case=gen\n\
             участвовать\tучаствовать\tVERB\tverb_form=infinitive|aspect=impf\n\
             в\tв\tPREP\t\n\
             развитии\tразвитие\tNOUN\tgender=neut|number=sing|case=prep\n\
             сюжета\tсюжет\tNOUN\tgender=masc|number=sing|case=gen\n\
             помочь\tпомочь\tVERB\tverb_form=infinitive|aspect=perf\n\
             охранникам\tохранник\tNOUN\tgender=masc|number=plur|case=dat|animacy=anim\n\
             прекратить\tпрекратить\tVERB\tverb_form=infinitive|aspect=perf\n\
             эти\tэтот\tADJ\tnumber=plur|case=acc|adj_form=full\n\
             действия\tдействие\tNOUN\tgender=neut|number=plur|case=acc\n",
        );

        let direct = LinguisticFactStore::new("проверить это на деле", &lexicon);
        let direct_frames = direct
            .government_frames()
            .iter()
            .filter(|frame| frame.kind == GovernmentFrameKind::Verb)
            .collect::<Vec<_>>();
        assert_eq!(direct_frames.len(), 1);
        assert_eq!(direct_frames[0].dependent.token.text, "это");
        assert!(!direct_frames[0].is_conflict());

        let preposition_after_direct =
            LinguisticFactStore::new("проверять на предмет экстремизма", &lexicon);
        assert!(!preposition_after_direct
            .government_frames()
            .iter()
            .any(|frame| frame.kind == GovernmentFrameKind::Verb));

        let prepositional = LinguisticFactStore::new("участвовать в развитии сюжета", &lexicon);
        let prepositional_frames = prepositional
            .government_frames()
            .iter()
            .filter(|frame| frame.kind == GovernmentFrameKind::Verb)
            .collect::<Vec<_>>();
        assert_eq!(prepositional_frames.len(), 1);
        assert_eq!(prepositional_frames[0].dependent.token.text, "развитии");
        assert!(!prepositional_frames[0].is_conflict());

        let infinitive_boundary =
            LinguisticFactStore::new("помочь охранникам прекратить эти действия", &lexicon);
        let infinitive_frames = infinitive_boundary
            .government_frames()
            .iter()
            .filter(|frame| frame.kind == GovernmentFrameKind::Verb)
            .collect::<Vec<_>>();
        assert!(infinitive_frames.iter().any(|frame| {
            frame.governor.token.text == "помочь"
                && frame.dependent.token.text == "охранникам"
                && !frame.is_conflict()
        }));
        assert!(infinitive_frames.iter().all(|frame| {
            !(frame.governor.token.text == "помочь"
                && frame.dependent.token.text == "действия")
        }));
    }

    #[test]
    fn clause_boundary_map_blocks_links_across_subordinator() {
        let tokens = tokenize("проверять что проекту");
        let map = ClauseBoundaryMap::from_text_tokens("проверять что проекту", &tokens);

        let blockers = map.blockers_between_tokens(0, 4);

        assert_eq!(blockers, vec![SuppressionReason::ClauseBoundary]);
        assert!(map.boundaries().iter().any(|boundary| {
            boundary.marker.canonical == "что" && boundary.kind == ClauseBoundaryKind::BeforeMarker
        }));
    }

    #[test]
    fn verb_government_frame_is_blocked_across_clause_boundary() {
        let lexicon = MorphLexicon::parse_tsv(
            "проверять\tпроверять\tVERB\tverb_form=infinitive|aspect=impf\n\
             что\tчто\tCONJ\tindecl\n\
             проекту\tпроект\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n",
        );
        let facts = LinguisticFactStore::new("проверять что проекту", &lexicon);

        assert!(facts
            .government_frames()
            .iter()
            .all(|frame| {
                !(frame.kind == GovernmentFrameKind::Verb
                    && frame.governor.token.text == "проверять"
                    && frame.dependent.token.text == "проекту")
            }));
    }


    #[test]
    fn explicit_preverbal_subject_allows_postverbal_government_conflict() {
        let morph = MorphLexicon::demo();
        let facts = LinguisticFactStore::new("Сервис управляет воркер.", &morph);
        let frame = facts
            .government_frames()
            .iter()
            .find(|frame| {
                frame.kind == GovernmentFrameKind::Verb
                    && frame.governor.token.text == "управляет"
                    && frame.dependent.token.text == "воркер"
            })
            .expect("verb government frame");
        assert_eq!(
            frame.compatibility,
            crate::morph::MorphCompatibility::Incompatible
        );
        assert!(frame.confidence.is_actionable(), "{frame:?}");
        assert!(!frame
            .blockers
            .contains(&SuppressionReason::CompetingSubjectRole));
    }

    #[test]
    fn coordinated_preverbal_objects_do_not_disable_postverbal_subject_guard() {
        let morph = MorphLexicon::demo();
        let facts = LinguisticFactStore::new("Сервис и сервер проверил инженер.", &morph);
        let frame = facts
            .government_frames()
            .iter()
            .find(|frame| {
                frame.kind == GovernmentFrameKind::Verb
                    && frame.governor.token.text == "проверил"
                    && frame.dependent.token.text == "инженер"
            })
            .expect("verb government frame");
        assert!(
            frame
                .blockers
                .contains(&SuppressionReason::CompetingSubjectRole),
            "{frame:?}"
        );
        assert!(!frame.confidence.is_actionable(), "{frame:?}");
    }

    #[test]
    fn postverbal_subject_guard_remains_for_inverted_clause() {
        let morph = MorphLexicon::demo();
        let facts = LinguisticFactStore::new("Проектом управляет воркер.", &morph);
        let frame = facts
            .government_frames()
            .iter()
            .find(|frame| {
                frame.kind == GovernmentFrameKind::Verb
                    && frame.governor.token.text == "управляет"
                    && frame.dependent.token.text == "воркер"
            })
            .expect("verb government frame");
        assert!(
            frame
                .blockers
                .contains(&SuppressionReason::CompetingSubjectRole),
            "{frame:?}"
        );
        assert!(!frame.confidence.is_actionable(), "{frame:?}");
    }
}

#[cfg(test)]
mod short_adjective_genitive_attachment_tests {
    use super::*;
    use crate::morph::MorphLexicon;

    #[test]
    fn short_adjective_homonym_does_not_hide_direct_object_head() {
        let lexicon = MorphLexicon::parse_tsv(
            "проверить\tпроверить\tVERB\tverb_form=infinitive|aspect=perf\n\
             права\tправо\tNOUN\tgender=neut|number=plur|case=acc|animacy=inan\n\
             права\tправый\tADJS\tgender=fem|number=sing|adj_form=short\n\
             доступа\tдоступ\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
             доступ\tдоступ\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
             нового\tновый\tADJF\tgender=masc|number=sing|case=gen|adj_form=full\n",
        );
        for (text, dependent, conflict) in [
            ("проверить права доступа", "права", false),
            ("проверить доступа", "доступа", true),
            ("проверить нового доступа", "доступа", true),
        ] {
            let facts = LinguisticFactStore::new(text, &lexicon);
            let frames = facts.government_frames().iter().filter(|frame| {
                frame.kind == GovernmentFrameKind::Verb
                    && frame.source == GovernmentFrameSource::VerbValencySeed
            }).collect::<Vec<_>>();
            assert_eq!(frames.len(), 1, "{text}: {frames:?}");
            assert_eq!(frames[0].dependent.token.text, dependent, "{text}");
            assert_eq!(frames[0].is_conflict(), conflict, "{text}");
        }
    }
}
