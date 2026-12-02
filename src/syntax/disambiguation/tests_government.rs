#[test]
    fn numeral_government_resolves_case_number_homonym() {
        let tsv = "два\tдва\tNUMR\tcase=nom|num_class=paucal\n\
             дома\tдом\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
             дома\tдом\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n";
        let (readings, trace) = run("два дома", tsv);

        assert_eq!(readings[2].len(), 1);
        assert_eq!(readings[2][0].features.case, Some(crate::morph::Case::Genitive));
        assert_eq!(readings[2][0].features.number, Some(crate::morph::Number::Singular));
        assert!(trace.eliminations.iter().any(|elimination| {
            elimination.constraint == DisambiguationConstraint::NumeralCaseNumberGovernment
                && elimination.evidence_form == "два"
                && elimination.eliminated_features.contains("number=plur")
        }));
    }

    #[test]
    fn numeral_government_reaches_head_across_reliable_modifiers() {
        let tsv = "пять\tпять\tNUMR\tcase=nom|num_class=many\n\
             новых\tновый\tADJ\tnumber=plur|case=gen|adj_form=full\n\
             домов\tдом\tNOUN\tgender=masc|number=plur|case=gen|animacy=inan\n\
             домов\tдом\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n";
        let (readings, trace) = run("пять новых домов", tsv);

        assert_eq!(readings[4].len(), 1);
        assert_eq!(readings[4][0].features.number, Some(crate::morph::Number::Plural));
        assert!(trace.eliminations.iter().any(|elimination| {
            elimination.constraint == DisambiguationConstraint::NumeralCaseNumberGovernment
                && elimination.token_index == crate::analysis::TokenIndex::new(4)
        }));
    }

    #[test]
    fn numeral_government_preserves_real_error_and_resolves_safe_oblique_case() {
        let wrong = "два\tдва\tNUMR\tcase=nom|num_class=paucal\n\
             дом\tдом\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n";
        let (wrong_readings, wrong_trace) = run("два дом", wrong);
        assert_eq!(wrong_readings[2].len(), 1);
        assert!(wrong_trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::NumeralCaseNumberGovernment
        }));

        let oblique = "двум\tдва\tNUMR\tcase=dat|num_class=paucal\n\
             домам\tдом\tNOUN\tgender=masc|number=plur|case=dat|animacy=inan\n\
             домам\tдом\tNOUN\tgender=masc|number=plur|case=ins|animacy=inan\n";
        let (oblique_readings, oblique_trace) = run("двум домам", oblique);
        assert_eq!(oblique_readings[2].len(), 1);
        assert_eq!(
            oblique_readings[2][0].features.case,
            Some(crate::morph::Case::Dative)
        );
        assert!(oblique_trace.eliminations.iter().any(|elimination| {
            elimination.constraint == DisambiguationConstraint::NumeralCaseNumberGovernment
                && elimination.eliminated_features.contains("case=ins")
        }));
    }



    #[test]
    fn numeral_government_keeps_genitive_cardinal_ambiguous_without_context() {
        let tsv = "двух\tдва\tNUMR\tcase=gen|num_class=paucal\n\
             двух\tдва\tNUMR\tcase=prep|num_class=paucal\n\
             домов\tдом\tNOUN\tgender=masc|number=plur|case=gen|animacy=inan\n\
             домов\tдом\tNOUN\tgender=masc|number=plur|case=prep|animacy=inan\n";
        let (readings, trace) = run("двух домов", tsv);

        assert_eq!(readings[2].len(), 2);
        assert!(trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::NumeralCaseNumberGovernment
        }));
    }

    #[test]
    fn first_person_verb_government_can_remove_nominative_object_reading() {
        let tsv = "проверяю\tпроверять\tVERB\tnumber=sing|person=1|tense=pres|verb_form=finite\n\
             двадцать\tдвадцать\tNUMR\tcase=nom|num_class=many\n\
             двадцать\tдвадцать\tNUMR\tcase=acc|num_class=many\n";
        let (readings, trace) = run("проверяю двадцать", tsv);

        assert_eq!(readings[2].len(), 1);
        assert_eq!(readings[2][0].features.case, Some(crate::morph::Case::Accusative));
        assert!(trace.eliminations.iter().any(|elimination| {
            elimination.constraint == DisambiguationConstraint::VerbCaseGovernment
                && elimination.token_index == crate::analysis::TokenIndex::new(2)
                && elimination.eliminated_features.contains("case=nom")
        }));
    }

    #[test]
    fn third_person_verb_government_preserves_nominative_subject_alternative() {
        let tsv = "проверяет\tпроверять\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite\n\
             двадцать\tдвадцать\tNUMR\tcase=nom|num_class=many\n\
             двадцать\tдвадцать\tNUMR\tcase=acc|num_class=many\n";
        let (readings, trace) = run("проверяет двадцать", tsv);

        assert_eq!(readings[2].len(), 2);
        assert!(trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::VerbCaseGovernment
                || !elimination.eliminated_features.contains("case=nom")
        }));
    }

    #[test]
    fn verb_government_reaches_head_through_reliable_modifier() {
        let tsv = "проверяет\tпроверять\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite\n\
             важные\tважный\tADJ\tnumber=plur|case=acc|adj_form=full|degree=pos\n\
             задачи\tзадача\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
             задачи\tзадача\tNOUN\tgender=fem|number=plur|case=acc|animacy=inan\n";
        let (readings, trace) = run("проверяет важные задачи", tsv);

        assert_eq!(readings[4].len(), 1);
        assert_eq!(readings[4][0].features.case, Some(crate::morph::Case::Accusative));
        assert!(trace.eliminations.iter().any(|elimination| {
            elimination.constraint == DisambiguationConstraint::VerbCaseGovernment
                && elimination.token_index == crate::analysis::TokenIndex::new(4)
                && elimination.evidence_form == "проверяет"
                && elimination.eliminated_features.contains("case=gen")
        }));
    }

    #[test]
    fn verb_government_reaches_head_through_two_reliable_modifiers() {
        let tsv = "проверяет\tпроверять\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite\n\
             новые\tновый\tADJ\tnumber=plur|case=acc|adj_form=full|degree=pos\n\
             важные\tважный\tADJ\tnumber=plur|case=acc|adj_form=full|degree=pos\n\
             задачи\tзадача\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
             задачи\tзадача\tNOUN\tgender=fem|number=plur|case=acc|animacy=inan\n";
        let (readings, _) = run("проверяет новые важные задачи", tsv);

        assert_eq!(readings[6].len(), 1);
        assert_eq!(readings[6][0].features.case, Some(crate::morph::Case::Accusative));
    }

    #[test]
    fn verb_government_crosses_only_reviewed_adverbs_not_arbitrary_words() {
        let tsv = "проверяет\tпроверять\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite\n\
             быстро\tбыстро\tADVB\tindecl\n\
             обычно\tобычно\tADVB\tindecl\n\
             задачи\tзадача\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
             задачи\tзадача\tNOUN\tgender=fem|number=plur|case=acc|animacy=inan\n";
        let (readings, trace) = run("проверяет быстро задачи", tsv);
        assert_eq!(readings[4].len(), 1);
        assert!(trace.eliminations.iter().any(|e| e.constraint == DisambiguationConstraint::VerbCaseGovernment));
        for text in ["проверяет обычно задачи", "проверяет быстро\nзадачи", "проверяет, быстро задачи"] {
            let (readings, trace) = run(text, tsv);
            assert_eq!(readings.last().unwrap().len(), 2, "{text}");
            assert!(trace.eliminations.iter().all(|e| e.constraint != DisambiguationConstraint::VerbCaseGovernment), "{text}");
        }
    }

    #[test]
    fn negated_accusative_governor_preserves_genitive_alternative_in_disambiguation() {
        let tsv = "не\tне\tPRCL\t\n\
             проверяет\tпроверять\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite\n\
             задачи\tзадача\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
             задачи\tзадача\tNOUN\tgender=fem|number=plur|case=acc|animacy=inan\n";
        let (readings, trace) = run("не проверяет задачи", tsv);
        assert_eq!(readings[4].len(), 2);
        assert!(trace.eliminations.iter().all(|e| e.constraint != DisambiguationConstraint::VerbCaseGovernment));
    }

    #[test]
    fn verb_government_through_modifier_preserves_real_error() {
        let tsv = "проверяет\tпроверять\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite\n\
             важной\tважный\tADJ\tgender=fem|number=sing|case=ins|adj_form=full|degree=pos\n\
             задачей\tзадача\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n";
        let (readings, trace) = run("проверяет важной задачей", tsv);

        assert_eq!(readings[4].len(), 1);
        assert!(trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::VerbCaseGovernment
                || elimination.token_index != crate::analysis::TokenIndex::new(4)
        }));
    }

    #[test]
    fn verb_case_government_prunes_incompatible_oblique_homonym() {
        let tsv = "помогает\tпомогать\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite\n\
             цели\tцель\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
             цели\tцель\tNOUN\tgender=fem|number=sing|case=dat|animacy=inan\n";
        let (readings, trace) = run("помогает цели", tsv);

        assert_eq!(readings[2].len(), 1);
        assert_eq!(readings[2][0].features.case, Some(crate::morph::Case::Dative));
        assert!(trace.eliminations.iter().any(|elimination| {
            elimination.constraint == DisambiguationConstraint::VerbCaseGovernment
                && elimination.eliminated_features.contains("case=gen")
                && elimination.evidence_form == "помогает"
        }));
    }

    #[test]
    fn verb_case_government_preserves_real_error_and_possible_postverbal_subject() {
        let wrong = "помогает\tпомогать\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite\n\
             целью\tцель\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n";
        let (wrong_readings, wrong_trace) = run("помогает целью", wrong);
        assert_eq!(wrong_readings[2].len(), 1);
        assert!(wrong_trace
            .eliminations
            .iter()
            .all(|item| item.constraint != DisambiguationConstraint::VerbCaseGovernment));

        let subject = "помогает\tпомогать\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite\n\
             команда\tкоманда\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             команда\tкоманда\tNOUN\tgender=fem|number=sing|case=dat|animacy=inan\n";
        let (subject_readings, _) = run("помогает команда", subject);
        assert_eq!(subject_readings[2].len(), 2);
        assert!(subject_readings[2]
            .iter()
            .any(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative)));
    }

#[test]
fn numeral_government_does_not_prune_indeclinable_case_or_number_readings() {
    let tsv = "два\tдва\tNUMR\tcase=nom|gender=neut|num_class=paucal\n\
               ревью\tревью\tNOUN\tgender=neut|number=sing|case=gen|animacy=inan|indecl\n\
               ревью\tревью\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan|indecl\n\
               ревью\tревью\tNOUN\tgender=neut|number=plur|case=nom|animacy=inan|indecl\n";
    let (readings, trace) = run("два ревью", tsv);
    assert_eq!(readings[2].len(), 3, "indeclinable readings must stay explicit");
    assert!(readings[2].iter().any(|analysis| {
        analysis.features.case == Some(crate::morph::Case::Nominative)
            && analysis.features.number == Some(crate::morph::Number::Plural)
    }));
    assert!(trace.eliminations.iter().all(|elimination| {
        elimination.constraint != DisambiguationConstraint::NumeralCaseNumberGovernment
            || elimination.token_index != crate::analysis::TokenIndex::new(2)
    }));
}
