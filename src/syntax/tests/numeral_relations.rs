    #[test]
    fn numeral_relations_do_not_jump_over_verbs_to_homonymous_late_nouns() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "два\tдва\tNUMR\tgender=masc|number=plur|case=nom\n\
             двадцать\tдвадцать\tNUMR\tcase=nom\n\
             новых\tновый\tADJ\tnumber=plur|case=gen\n\
             новых\tновое\tNOUN\tnumber=plur|case=gen\n\
             дома\tдом\tNOUN\tgender=masc|number=sing|case=gen\n\
             стояли\tстоять\tVERB\tnumber=plur|tense=past\n\
             рядом\tрядом\tADV\t\n\
             рядом\tряд\tNOUN\tgender=masc|number=sing|case=ins\n",
        );

        for text in [
            "Два новых дома стояли рядом.",
            "Двадцать два новых дома стояли рядом.",
        ] {
            let document = MorphosyntaxDocument::new(text, &lexicon);
            let relations = document
                .relations_by_kind(MorphosyntacticRelationKind::NumeralCaseNumberGovernment)
                .collect::<Vec<_>>();

            assert!(
                relations
                    .iter()
                    .any(|relation| relation.dependent.token.text == "дома"),
                "{text}"
            );
            assert!(
                relations
                    .iter()
                    .all(|relation| relation.dependent.token.text != "рядом"),
                "{text}: {relations:#?}"
            );
        }
    }

    #[test]
    fn compound_numeral_relations_require_numeral_readings_for_every_component() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "три\tтри\tNUMR\tcase=nom\n\
             дня\tдень\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
             на\tна\tPREP\t\n\
             подготовку\tподготовка\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             бакса\tбакс\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
             за\tза\tPREP\t\n\
             галлон\tгаллон\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             двадцать\tдвадцать\tNUMR\tcase=nom\n\
             два\tдва\tNUMR\tcase=nom\n\
             новых\tновый\tADJF\tnumber=plur|case=gen|adj_form=full\n\
             дом\tдом\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             дома\tдом\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n",
        );

        for text in ["три дня на подготовку", "три бакса за галлон"] {
            let facts = LinguisticFactStore::new(text, &lexicon);
            assert!(
                facts
                    .government_frames()
                    .iter()
                    .filter(|frame| frame.kind == GovernmentFrameKind::Numeral)
                    .all(|frame| frame.dependent.token.text != "подготовку"
                        && frame.dependent.token.text != "галлон"),
                "{text}"
            );
        }

        let valid_compound = LinguisticFactStore::new("двадцать два дома", &lexicon);
        assert!(valid_compound.government_frames().iter().any(|frame| {
            frame.kind == GovernmentFrameKind::Numeral
                && frame.dependent.token.text == "дома"
                && !frame.is_conflict()
        }));

        let true_error = LinguisticFactStore::new("двадцать два новых дом", &lexicon);
        assert!(true_error.government_frames().iter().any(|frame| {
            frame.kind == GovernmentFrameKind::Numeral
                && frame.dependent.token.text == "дом"
                && frame.is_conflict()
        }));
    }
