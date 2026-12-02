    #[test]
    fn subject_predicate_context_prunes_non_predicate_reading() {
        let tsv = "девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             стала\tстать\tVERB\tgender=fem|number=sing|tense=past|verb_form=finite\n\
             стала\tсталь\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n";
        let (readings, trace) = run("девочка стала", tsv);

        assert_eq!(readings[2].len(), 1);
        assert_eq!(readings[2][0].pos, PartOfSpeech::Verb);
        assert!(trace.eliminations.iter().any(|e| {
            e.constraint == DisambiguationConstraint::SubjectPredicateAgreement
                && e.token_index == crate::analysis::TokenIndex::new(2)
                && e.evidence_form == "девочка"
                && e.eliminated_lemma == "сталь"
        }));
    }

    #[test]
    fn subject_predicate_context_prunes_incompatible_predicate_reading() {
        let tsv = "девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             пришла\tприйти\tVERB\tgender=fem|number=sing|tense=past|verb_form=finite\n\
             пришла\tприйти\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite\n";
        let (readings, trace) = run("девочка пришла", tsv);

        assert_eq!(readings[2].len(), 1);
        assert_eq!(readings[2][0].features.gender, Some(crate::morph::Gender::Feminine));
        assert!(trace.eliminations.iter().any(|e| {
            e.constraint == DisambiguationConstraint::SubjectPredicateAgreement
                && e.eliminated_features.contains("gender=masc")
        }));
    }

    #[test]
    fn subject_predicate_context_preserves_mixed_adverb_before_reliable_predicate() {
        let tsv = "девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             быстро\tбыстро\tADVB\tindecl\n\
             быстро\tбыстрый\tADJ\tgender=neut|number=sing|adj_form=short|degree=pos\n\
             пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite\n";
        let (readings, trace) = run("девочка быстро пришёл", tsv);

        assert_eq!(readings[2].len(), 2);
        assert!(readings[2].iter().any(|analysis| analysis.pos == PartOfSpeech::Adverb));
        assert!(trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::SubjectPredicateAgreement
                || elimination.token_index != crate::analysis::TokenIndex::new(2)
        }));
    }

    #[test]
    fn subject_predicate_context_preserves_gender_compatible_mixed_adverb_before_verb() {
        let tsv = "окно\tокно\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n\
             быстро\tбыстро\tADVB\tindecl\n\
             быстро\tбыстрый\tADJ\tgender=neut|number=sing|adj_form=short|degree=pos\n\
             закрылось\tзакрыться\tVERB\tgender=neut|number=sing|tense=past|verb_form=finite\n";
        let (readings, trace) = run("окно быстро закрылось", tsv);

        assert_eq!(readings[2].len(), 2);
        assert!(readings[2].iter().any(|analysis| analysis.pos == PartOfSpeech::Adverb));
        assert!(trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::SubjectPredicateAgreement
                || elimination.token_index != crate::analysis::TokenIndex::new(2)
        }));
    }

    #[test]
    fn short_adjective_predicate_gender_error_is_not_pruned_away() {
        let tsv = "девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             готов\tготовый\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n";
        let (readings, trace) = run("девочка готов", tsv);

        assert!(trace.is_empty(), "incompatible short predicate must remain visible");
        assert_eq!(readings[0].len(), 1);
        assert_eq!(readings[2].len(), 1);
    }

    #[test]
    fn real_subject_predicate_error_is_not_pruned_away() {
        let tsv = "девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite\n";
        let (readings, trace) = run("девочка пришёл", tsv);

        assert!(trace.is_empty(), "no compatible pair exists, detector must see the error");
        assert_eq!(readings[0].len(), 1);
        assert_eq!(readings[2].len(), 1);
    }

    #[test]
    fn subject_predicate_context_respects_numeral_government_resolution() {
        let tsv = "два\tдва\tNUM\tnumber=plur|case=nom\n\
             новых\tновый\tADJ\tnumber=plur|case=gen|adj_form=full\n\
             дома\tдом\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
             дома\tдом\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n\
             стояли\tстоять\tVERB\tnumber=plur|tense=past|verb_form=finite\n";
        let (readings, trace) = run("два новых дома стояли", tsv);

        assert_eq!(readings[4].len(), 1, "quantity constraint resolves the head first");
        assert_eq!(readings[4][0].features.case, Some(crate::morph::Case::Genitive));
        assert_eq!(readings[4][0].features.number, Some(crate::morph::Number::Singular));
        assert!(trace.eliminations.iter().any(|e| {
            e.constraint == DisambiguationConstraint::NumeralCaseNumberGovernment
                && e.token_index == crate::analysis::TokenIndex::new(4)
        }));
        assert!(!trace
            .eliminations
            .iter()
            .any(|e| e.constraint == DisambiguationConstraint::SubjectPredicateAgreement));
    }

    #[test]
    fn sentence_final_short_predicate_role_projection_removes_oblique_noun_homonyms() {
        let tsv = "девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             готов\tгот\tNOUN\tgender=masc|number=plur|case=acc|animacy=anim\n\
             готов\tгот\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\n\
             готов\tготовый\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n";
        let (readings, trace) = run("девочка готов", tsv);

        assert_eq!(readings[2].len(), 1);
        assert_eq!(readings[2][0].pos, PartOfSpeech::Adjective);
        assert_eq!(readings[2][0].lemma, "готовый");
        assert_eq!(
            trace
                .eliminations
                .iter()
                .filter(|elimination| {
                    elimination.constraint
                        == DisambiguationConstraint::SubjectPredicateRoleProjection
                        && elimination.token_index == crate::analysis::TokenIndex::new(2)
                })
                .count(),
            2
        );
        assert!(trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::SubjectPredicateAgreement
                || elimination.token_index != crate::analysis::TokenIndex::new(2)
        }));
    }

    #[test]
    fn short_predicate_role_projection_requires_sentence_final_boundary() {
        let tsv = "девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             готов\tгот\tNOUN\tgender=masc|number=plur|case=acc|animacy=anim\n\
             готов\tготовый\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             проект\tпроект\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n";
        let (readings, trace) = run("девочка готов проект", tsv);

        assert_eq!(readings[2].len(), 2);
        assert!(trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::SubjectPredicateRoleProjection
        }));
    }

    #[test]
    fn sentence_final_predicate_projects_ambiguous_subject_to_nominative() {
        let tsv = "дверь\tдверь\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             дверь\tдверь\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             закрыт\tзакрыть\tPRTS\tgender=masc|number=sing|tense=past|aspect=perf|voice=pass|adj_form=short\n";
        let (readings, trace) = run("дверь закрыт", tsv);

        assert_eq!(readings[0].len(), 1);
        assert_eq!(readings[0][0].features.case, Some(crate::morph::Case::Nominative));
        assert!(trace.eliminations.iter().any(|elimination| {
            elimination.constraint == DisambiguationConstraint::SubjectPredicateRoleProjection
                && elimination.token_index == crate::analysis::TokenIndex::new(0)
                && elimination.eliminated_features.contains("case=acc")
        }));
        assert!(trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::SubjectPredicateAgreement
                || elimination.token_index != crate::analysis::TokenIndex::new(2)
        }));
    }

    #[test]
    fn ambiguous_subject_is_not_projected_before_nonfinal_predicate() {
        let tsv = "дверь\tдверь\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             дверь\tдверь\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             закрыл\tзакрыть\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite\n\
             мастер\tмастер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n";
        let (readings, trace) = run("дверь закрыл мастер", tsv);

        assert_eq!(readings[0].len(), 2);
        assert!(trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::SubjectPredicateRoleProjection
                || elimination.token_index != crate::analysis::TokenIndex::new(0)
        }));
    }

#[test]
fn first_person_pronoun_eliminates_imperative_homonym_before_agreement_pruning() {
    let morph = MorphLexicon::parse_tsv(
        "я\tя\tNPRO\tnumber=sing|case=nom|person=1\n\
         пришли\tприйти\tVERB\tnumber=plur|tense=past|mood=ind\n\
         пришли\tприслать\tVERB\tnumber=sing|person=2|mood=impr\n",
    );
    let store = LinguisticFactStore::new("Я пришли", &morph);
    assert!(store.disambiguation().eliminations.iter().any(|elimination| {
        elimination.form == "пришли"
            && elimination.eliminated_lemma == "прислать"
            && elimination.constraint == DisambiguationConstraint::SubjectPredicateRoleProjection
    }));
    assert!(store.disambiguation().eliminations.iter().all(|elimination| {
        !(elimination.form == "пришли" && elimination.eliminated_lemma == "прийти")
    }));
    assert!(store
        .agreement_graph()
        .conflicts_by_kind(AgreementGraphEdgeKind::SubjectPredicate)
        .next()
        .is_some());
}

#[test]
fn preposed_object_of_imperative_homonym_preserves_both_case_readings() {
    let tsv = "документы\tдокумент\tNOUN\tmasc|plur|nomn|inan\n\
         документы\tдокумент\tNOUN\tmasc|plur|accs|inan\n\
         вышли\tвыйти\tVERB\tplur|past|indc|intr\n\
         вышли\tвыслать\tVERB\tsing|2per|impr|tran\n";
    let (readings, trace) = run("Документы вышли", tsv);
    assert_eq!(readings[0].len(), 2);
    assert_eq!(readings[2].len(), 2);
    assert!(trace.eliminations.iter().all(|e| !matches!(
        e.constraint,
        DisambiguationConstraint::SubjectPredicateAgreement
            | DisambiguationConstraint::SubjectPredicateRoleProjection
    )));
}
