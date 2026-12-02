    #[test]
    fn compound_numeral_case_propagates_from_preposition_licensed_component() {
        let tsv = "для\tдля\tPREP\tindecl\n\
             для\tдлить\tGRND\tverb_form=gerund|aspect=impf\n\
             двадцати\tдвадцать\tNUMR\tcase=gen|num_class=many\n\
             двадцати\tдвадцать\tNUMR\tcase=dat|num_class=many\n\
             двух\tдва\tNUMR\tcase=acc|animacy=anim|num_class=paucal\n\
             двух\tдва\tNUMR\tcase=gen|num_class=paucal\n\
             двух\tдва\tNUMR\tcase=prep|num_class=paucal\n\
             домов\tдом\tNOUN\tgender=masc|number=plur|case=gen|animacy=inan\n\
             домов\tдом\tNOUN\tgender=masc|number=plur|case=prep|animacy=inan\n";
        let (readings, trace) = run("Для двадцати двух домов", tsv);

        assert_eq!(readings[2].len(), 1);
        assert_eq!(readings[2][0].features.case, Some(crate::morph::Case::Genitive));
        assert_eq!(readings[4].len(), 1);
        assert_eq!(readings[4][0].features.case, Some(crate::morph::Case::Genitive));
        assert_eq!(readings[6].len(), 1);
        assert_eq!(readings[6][0].features.case, Some(crate::morph::Case::Genitive));
        assert!(trace.eliminations.iter().any(|elimination| {
            elimination.constraint == DisambiguationConstraint::CompoundNumeralCaseAgreement
                && elimination.token_index == crate::analysis::TokenIndex::new(4)
                && elimination.evidence_form == "двадцати"
        }));
    }

    #[test]
    fn compound_numeral_case_does_not_link_invalid_component_order() {
        let tsv = "два\tдва\tNUMR\tcase=gen|num_class=paucal\n\
             три\tтри\tNUMR\tcase=gen|num_class=paucal\n\
             три\tтри\tNUMR\tcase=dat|num_class=paucal\n";
        let (readings, trace) = run("два три", tsv);

        assert_eq!(readings[2].len(), 2);
        assert!(trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::CompoundNumeralCaseAgreement
        }));
    }

    #[test]
    fn compound_numeral_case_preserves_real_component_error_without_target_reading() {
        let tsv = "двадцати\tдвадцать\tNUMR\tcase=gen|num_class=many\n\
             двум\tдва\tNUMR\tcase=dat|num_class=paucal\n";
        let (readings, trace) = run("двадцати двум", tsv);

        assert_eq!(readings[2].len(), 1);
        assert_eq!(readings[2][0].features.case, Some(crate::morph::Case::Dative));
        assert!(trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::CompoundNumeralCaseAgreement
        }));
    }

    #[test]
    fn compound_hundred_projection_preserves_uppercase_abbreviation_boundary() {
        let lexicon = MorphLexicon::parse_tsv(concat!(
            "сто\tсто\tNUMR\tcase=nom\n",
            "сто\tсто\tNUMR\tcase=acc\n",
            "сто\tсто\tNOUN\tgender=fem|number=sing|case=nom|Abbr|Fixd\n",
        ));
        let raw = lexicon.analyze("сто");
        assert_eq!(raw.len(), 3);
        for surface in ["сто", "Сто"] {
            let (class, readings) = compound_component_readings(surface, raw.clone()).unwrap();
            assert_eq!(class, NumeralComponentClass::Hundred);
            assert_eq!(readings.len(), 2);
            assert!(readings.iter().all(|a| a.pos == PartOfSpeech::Numeral));
        }
        assert!(compound_component_readings("СТО", raw.clone()).is_none());
        assert!(compound_component_readings("", raw.clone()).is_none());
        assert_eq!(lexicon.analyze("сто"), raw);
        assert!(compound_component_readings("сто", raw.into_iter().filter(|a| a.pos == PartOfSpeech::Noun).collect()).is_none());
    }
