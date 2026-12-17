#[cfg(test)]
mod fronted_relative_tests {
    use super::*;
    use crate::analysis::TokenIndex;
    use crate::morph::MorphLexicon;

    fn lexicon() -> MorphLexicon {
        MorphLexicon::parse_tsv(concat!(
            "сайт\tсайт\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
            "портал\tпортал\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
            "и\tи\tCONJ\tindecl\n",
            "код\tкод\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
            "код\tкод\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n",
            "скорость\tскорость\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
            "скорость\tскорость\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n",
            "работы\tработа\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n",
            "работы\tработа\tNOUN\tgender=fem|number=plur|case=nom|animacy=inan\n",
            "измерили\tизмерить\tVERB\tnumber=plur|tense=past|verb_form=finite|tran\n",
            "срок\tсрок\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
            "действия\tдействие\tNOUN\tgender=neut|number=sing|case=gen|animacy=inan\n",
            "исходный\tисходный\tADJF\tgender=masc|number=sing|case=acc|animacy=inan\n",
            "новая\tновый\tADJF\tgender=fem|number=sing|case=nom\n",
            "для\tдля\tPREP\tindecl\n",
            "которых\tкоторый\tADJF\tnumber=plur|case=gen\n",
            "которых\tкоторый\tADJF\tnumber=plur|case=acc|animacy=anim\n",
            "которой\tкоторый\tADJF\tgender=fem|number=sing|case=gen\n",
            "которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen\n",
            "которые\tкоторый\tADJF\tnumber=plur|case=acc|animacy=inan\n",
            "инженер\tинженер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
            "мы\tмы\tPRON\tnumber=plur|case=nom|person=1\n",
            "вчера\tвчера\tADVB\tindecl\n",
            "истёк\tистечь\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|intr\n",
            "проверил\tпроверить\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|tran\n",
            "проверили\tпроверить\tVERB\tnumber=plur|tense=past|verb_form=finite|tran\n",
            "достиг\tдостигнуть\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|tran\n",
            "вести\tвесть\tNOUN\tgender=fem|number=plur|case=nom|animacy=inan\n",
            "вести\tвести\tVERB\tINFn|tran\n",
        ))
    }

    fn raw(text: &str) -> Option<FrontedRelativeWitness> {
        let morph = lexicon();
        let tokens = tokenize(text);
        let index = tokens
            .iter()
            .position(|t| t.text.starts_with("котор"))
            .unwrap();
        let readings = tokens
            .iter()
            .map(|t| morph.analyze(t.text))
            .collect::<Vec<_>>();
        let witness = fronted_relative_witness(&tokens, index, |i| &readings[i]);
        assert_eq!(
            witness,
            fronted_relative_witness(&tokens, index, |i| morph.analyze(tokens[i].text))
        );
        witness
    }

    #[test]
    fn nominal_front_owns_the_slot_in_both_word_orders() {
        // Neither a mismatch with the outer noun nor the relative's
        // syncretic accusative may be used to choose an antecedent.
        for text in [
            "Сайт, код которых инженер проверил.",
            "Сайт, код которой проверил инженер.",
            "Сайт, исходный код которого инженер вчера проверил.",
            "Сайт и портал, код которых проверил инженер.",
        ] {
            let tokens = tokenize(text);
            let w = raw(text).expect(text);
            assert_eq!(tokens[w.comma_index].text, ",");
            assert_eq!(tokens[w.front_index].text, "код");
            assert_eq!(tokens[w.subject_index.unwrap()].text, "инженер");
            assert_eq!(tokens[w.predicate_index].text, "проверил");
            assert_eq!(w.front_role, FrontedNominalRole::DirectObject);
        }
    }

    #[test]
    fn ambiguous_front_is_not_a_proven_object_or_subject() {
        for text in [
            "Сайт, код которых проверили.",
            "Сайт, код которых мы проверил.",
            "Сайт, код которых инженер проверил инженер.",
            "Сайт, код которых проверил, инженер проверил.",
            "Сайт, код которых проверил\nинженер.",
            "Сайт, код которых проверил код.",
            "Сайт, срок которого проверил инженер.",
            "Сайт, код которых достиг инженер.",
            "Сайт, новая код которых проверил инженер.",
        ] {
            let w = raw(text).expect(text);
            assert_eq!(w.front_role, FrontedNominalRole::Unresolved, "{text}");
            assert_eq!(w.subject_index, None, "{text}");
        }
    }

    #[test]
    fn punctuation_homonyms_and_search_limits_do_not_invent_a_slot() {
        for text in [
            "Сайт, которых инженер проверил.",
            "Сайт код которых инженер проверил.",
            "Сайт, для которых инженер проверил.",
            "Сайт, код для которых инженер проверил.",
            "Сайт, код которые инженер проверил.",
            "Сайт, вести которых проверили.",
            "Сайт, новая которых инженер проверил.",
            "Сайт, неизвестноеслово которых инженер проверил.",
            "Сайт, код\nкоторых инженер проверил.",
            "Сайт, код которых инженер, проверил.",
            "Сайт, код которых инженер\nпроверил.",
            "Сайт, код которых инженер и портал проверили.",
            "Сайт, код которых инженер которые проверил.",
            "Сайт, код которых инженер.",
            "Сайт, исходный исходный исходный код которых инженер проверил.",
            "Сайт, код которых вчера вчера вчера вчера вчера инженер проверил.",
        ] {
            assert_eq!(raw(text), None, "{text}");
        }
        let limit = "Сайт, код которых вчера вчера вчера вчера инженер проверил.";
        assert_eq!(
            raw(limit).unwrap().front_role,
            FrontedNominalRole::DirectObject
        );
    }

    #[test]
    fn the_contextual_index_is_lazy_sorted_and_respects_islands() {
        let text = "Сайт, срок действия которого истёк. Портал, код которой проверил инженер.";
        let facts = LinguisticFactStore::new(text, &lexicon());
        assert!(facts.fronted_relatives.get().is_none());
        let ws = facts.fronted_relative_witnesses();
        assert!(std::ptr::eq(ws, facts.fronted_relative_witnesses()));
        assert_eq!(ws.len(), 2);
        assert!(ws[0].relative_index < ws[1].relative_index);
        assert_eq!(facts.tokens()[ws[0].front_index].text, "срок");
        assert_eq!(ws[0].front_role, FrontedNominalRole::Subject);
        assert_eq!(ws[0].subject_index, Some(ws[0].front_index));
        assert_eq!(ws[1].front_role.as_str(), "direct_object");
        assert_eq!(
            facts.fronted_relative_witness(ws[1].relative_index),
            Some(ws[1])
        );
        assert_eq!(
            facts.fronted_relative_witness(ws[1].subject_index.unwrap()),
            None
        );
        let quoted = LinguisticFactStore::new("«Сайт, код которого инженер проверил».", &lexicon());
        assert!(quoted.fronted_relative_witnesses().is_empty());
    }

    #[test]
    fn coordination_stops_before_the_inner_subject_or_a_nested_front() {
        for (text, split) in [
            ("Сайт и портал, которые мы проверили.", true),
            ("Сайт и портал, срок действия которого истёк.", true),
            ("Сайт и портал, скорость работы которых мы измерили.", true),
            ("Сайт и портал, которые мы; проверили.", false),
            ("Сайт и портал, которые мы проверил.", false),
            ("Сайт и портал, срок действия которого; истёк.", false),
        ] {
            let facts = LinguisticFactStore::new(text, &lexicon());
            let head = TokenIndex::new(4);
            let refs = facts.nominal_references().for_head(head);
            assert_eq!(
                refs.iter().any(|r| r.kind == NominalReferenceKind::Additive
                    && r.members == [TokenIndex::new(0), head]),
                split,
                "{text}: {refs:?}"
            );
        }
    }
}
