    #[test]
    fn adjacent_subject_relation_requires_safe_uncoordinated_context() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "мальчик\tмальчик\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             пришли\tприйти\tVERB\tnumber=plur|tense=past|mood=ind\n\
             украина\tУкраина\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan|Geox\n\
             турция\tТурция\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan|Geox\n\
             помогают\tпомогать\tVERB\tnumber=plur|tense=pres|mood=ind\n\
             михаил\tМихаил\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Name\n\
             тюрин\tТюрин\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Surn\n\
             отправятся\tотправиться\tVERB\tnumber=plur|tense=fut|mood=ind\n\
             в\tв\tPREP\t\n\
             президенты\tпрезидент\tNOUN\tgender=masc|number=plur|case=nom|animacy=anim\n\
             пройдёт\tпройти\tVERB\tgender=masc|number=sing|tense=fut|mood=ind\n\
             проект\tпроект\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             задача\tзадача\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             новая\tновый\tADJF\tgender=fem|number=sing|case=nom|adj_form=full\n\
             работа\tработа\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             набрали\tнабрать\tVERB\tnumber=plur|tense=past|mood=ind\n\
             набрала\tнабрать\tVERB\tgender=fem|number=sing|tense=past|mood=ind\n\
             в\tв\tPREP\t\n\
             комнате\tкомната\tNOUN\tgender=fem|number=sing|case=prep|animacy=inan\n",
        );

        let true_error = MorphosyntaxDocument::new("мальчик пришли", &lexicon);
        assert!(
            true_error
                .relations_by_kind(MorphosyntacticRelationKind::SubjectPredicateAgreement)
                .any(MorphosyntacticRelation::is_confident_rejection)
        );

        for text in [
            "Украина и Турция помогают",
            "Михаил Тюрин отправятся",
            "в президенты пройдёт",
            "Проект, задача, новая работа набрали",
        ] {
            let document = MorphosyntaxDocument::new(text, &lexicon);
            assert!(
                document
                    .relations_by_kind(MorphosyntacticRelationKind::SubjectPredicateAgreement)
                    .next()
                    .is_none(),
                "{text}"
            );
        }

        let compatible_tail = MorphosyntaxDocument::new(
            "Проект, задача, новая работа набрала",
            &lexicon,
        );
        assert!(compatible_tail
            .relations_by_kind(MorphosyntacticRelationKind::SubjectPredicateAgreement)
            .any(|relation| !relation.is_confident_rejection()));

        for text in [
            "Проект, новая работа набрали",
            "В комнате, новая работа набрали",
        ] {
            let document = MorphosyntaxDocument::new(text, &lexicon);
            assert!(
                document
                    .relations_by_kind(MorphosyntacticRelationKind::SubjectPredicateAgreement)
                    .any(MorphosyntacticRelation::is_confident_rejection),
                "{text}"
            );
        }
    }

    #[test]
    fn postposed_subject_relation_preserves_semantic_roles_in_reversed_text_order() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind\n\
             девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             двадцать\tдвадцать\tNUMR\tcase=nom|num_class=many\n\
             человек\tчеловек\tNOUN\tgender=masc|number=sing|case=gen|animacy=anim\n",
        );
        let document = MorphosyntaxDocument::new("пришёл девочка", &lexicon);
        let relation = document
            .relations_by_kind(MorphosyntacticRelationKind::SubjectPredicateAgreement)
            .find(|relation| relation.governor.token.text == "девочка")
            .expect("postposed subject relation");

        assert_eq!(relation.governor.role, MorphosyntacticRole::Subject);
        assert_eq!(relation.governor.token.text, "девочка");
        assert_eq!(relation.dependent.role, MorphosyntacticRole::Predicate);
        assert_eq!(relation.dependent.token.text, "пришёл");
        assert!(relation.is_confident_rejection());

        let quantitative = MorphosyntaxDocument::new("пришёл двадцать человек", &lexicon);
        assert!(quantitative
            .relations_by_kind(MorphosyntacticRelationKind::SubjectPredicateAgreement)
            .next()
            .is_none());
    }

    #[test]
    fn postposed_modified_subject_relation_uses_nominal_head_as_subject() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind\n\
             новая\tновый\tADJ\tgender=fem|number=sing|case=nom|adj_form=full|degree=pos\n\
             студентка\tстудентка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n",
        );
        let document = MorphosyntaxDocument::new("пришёл новая студентка", &lexicon);
        let relation = document
            .relations_by_kind(MorphosyntacticRelationKind::SubjectPredicateAgreement)
            .find(|relation| relation.governor.token.text == "студентка")
            .expect("modified postposed subject relation");

        assert_eq!(relation.governor.role, MorphosyntacticRole::Subject);
        assert_eq!(relation.dependent.role, MorphosyntacticRole::Predicate);
        assert_eq!(relation.dependent.token.text, "пришёл");
        assert!(relation.is_confident_rejection());
    }

    #[test]
    fn clause_candidates_require_unambiguous_nonimperative_predicates() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "мы\tмы\tNPRO\tnumber=plur|case=nom\n\
             будет\tбыть\tVERB\tnumber=sing|person=3|tense=fut|mood=ind\n\
             господь\tгосподь\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             ною\tныть\tVERB\tnumber=sing|person=1|tense=pres|mood=ind\n\
             ною\tной\tNOUN\tgender=masc|number=sing|case=dat|animacy=anim|Name\n\
             дурни\tдурень\tNOUN\tgender=masc|number=plur|case=nom|animacy=anim\n\
             прости\tпростить\tVERB\tnumber=sing|person=2|mood=impr\n\
             михаил\tМихаил\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Name\n\
             тюрин\tТюрин\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Surn\n\
             отправятся\tотправиться\tVERB\tnumber=plur|tense=fut|mood=ind\n",
        );

        let true_error = LinguisticFactStore::new("Мы будет", &lexicon);
        assert!(true_error.agreement_graph().conflicts_by_kind(
            AgreementGraphEdgeKind::SubjectPredicate
        ).next().is_some());

        for text in [
            "сказал Господь Ною",
            "дурни прости",
            "Михаил Тюрин отправятся",
        ] {
            let facts = LinguisticFactStore::new(text, &lexicon);
            assert!(
                facts
                    .agreement_graph()
                    .conflicts_by_kind(AgreementGraphEdgeKind::SubjectPredicate)
                    .next()
                    .is_none(),
                "{text}"
            );
        }
    }

    #[test]
    fn subject_candidates_reject_reciprocals_appositions_and_incomplete_names() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "мохамад\tмохамад\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Name\n\
             гавдат\tгавдат\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Surn\n\
             и\tи\tCONJ\t\n\
             вице-президент\tвице-президент\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             нельсон\tнельсон\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Name\n\
             выступали\tвыступать\tVERB\tnumber=plur|tense=past|mood=ind\n\
             украина\tукраина\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan|Geox\n\
             турция\tтурция\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan|Geox\n\
             друг\tдруг\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             другу\tдруг\tNOUN\tgender=masc|number=sing|case=dat|animacy=anim\n\
             помогают\tпомогать\tVERB\tnumber=plur|person=3|tense=pres|mood=ind\n\
             президент\tпрезидент\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             фифа\tфифа\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             сказал\tсказать\tVERB\tgender=masc|number=sing|tense=past|mood=ind\n\
             проблема\tпроблема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             решилось\tрешиться\tVERB\tgender=neut|number=sing|tense=past|mood=ind\n",
        );

        for text in [
            "Мохамад Гавдат и вице-президент Google Нельсон Маттос выступали",
            "Украина и Турция друг другу помогают",
            "Президент ФИФА сказал",
        ] {
            let facts = LinguisticFactStore::new(text, &lexicon);
            assert!(
                facts
                    .agreement_graph()
                    .conflicts_by_kind(AgreementGraphEdgeKind::SubjectPredicate)
                    .next()
                    .is_none(),
                "{text}"
            );
        }

        let true_error = LinguisticFactStore::new("проблема решилось", &lexicon);
        assert!(true_error
            .agreement_graph()
            .conflicts_by_kind(AgreementGraphEdgeKind::SubjectPredicate)
            .next()
            .is_some());
    }

    #[test]
    fn accusative_ambiguous_object_is_not_promoted_to_adjacent_subject() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "протокол\tпротокол\tNOUN\tgender=masc|number=sing|case=nom\n\
             протокол\tпротокол\tNOUN\tgender=masc|number=sing|case=acc\n\
             отправили\tотправить\tVERB\tnumber=plur|tense=past\n\
             мальчик\tмальчик\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             пришли\tприйти\tVERB\tnumber=plur|tense=past\n",
        );

        let object_before_verb = MorphosyntaxDocument::new("протокол отправили", &lexicon);
        assert!(
            object_before_verb
                .relations_by_kind(MorphosyntacticRelationKind::SubjectPredicateAgreement)
                .next()
                .is_none()
        );

        let proven_subject = MorphosyntaxDocument::new("мальчик пришли", &lexicon);
        assert!(
            proven_subject
                .relations_by_kind(MorphosyntacticRelationKind::SubjectPredicateAgreement)
                .any(MorphosyntacticRelation::is_confident_rejection)
        );
    }

    #[test]
    fn full_participles_are_not_adjacent_predicates_but_short_participles_are() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "организация\tорганизация\tNOUN\tgender=fem|number=sing|case=nom\n\
             объединённых\tобъединённый\tPRTF\tnumber=plur|case=gen|PRTF|past\n\
             наций\tнация\tNOUN\tgender=fem|number=plur|case=gen\n\
             дом\tдом\tNOUN\tgender=masc|number=sing|case=nom\n\
             построен\tпостроить\tPRTS\tgender=masc|number=sing|PRTS|past\n",
        );

        let name = MorphosyntaxDocument::new("Организация Объединённых Наций", &lexicon);
        assert!(
            name.relations_by_kind(MorphosyntacticRelationKind::SubjectPredicateAgreement)
                .all(|relation| relation.dependent.token.text != "Объединённых")
        );

        let short_predicate = MorphosyntaxDocument::new("Дом построен", &lexicon);
        assert!(
            short_predicate
                .relations_by_kind(MorphosyntacticRelationKind::SubjectPredicateAgreement)
                .any(|relation| {
                    relation.governor.token.text == "Дом"
                        && relation.dependent.token.text == "построен"
                })
        );
    }

    #[test]
    fn clause_subject_rejects_head_of_prepositional_modifier_group() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "с\tс\tPREP\tindecl\n\
             прочитанной\tпрочитать\tPRTF\tgender=fem|number=sing|case=ins|tense=past|aspect=perf|voice=pass\n\
             книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             спорили\tспорить\tVERB\tnumber=plur|tense=past|mood=ind|verb_form=finite\n",
        );
        let store = LinguisticFactStore::new("с прочитанной книга спорили", &lexicon);

        assert!(store
            .agreement_graph()
            .conflicts_by_kind(AgreementGraphEdgeKind::SubjectPredicate)
            .all(|edge| edge.left.token.text != "книга"));
    }
