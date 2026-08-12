    #[test]
    fn attributive_relations_require_unambiguous_adjective_and_noun_roles() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "красивый\tкрасивый\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             машина\tмашина\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             тренерском\tтренерский\tADJF\tgender=masc|number=sing|case=loct|adj_form=full\n\
             посту\tпост\tNOUN\tgender=masc|number=sing|case=loc2|animacy=inan\n\
             кочующим\tкочевать\tPRTF\tnumber=plur|case=datv|PRTF|pres|actv\n\
             из\tиз\tPREP\t\n\
             из\tиза\tNOUN\tgender=fem|number=plur|case=gent|animacy=anim|Name\n\
             другое\tдругой\tADJF\tgender=neut|number=sing|case=nom|adj_form=full\n\
             и\tи\tCONJ\t\n\
             и\tи\tNOUN\tgender=common|number=sing|case=nom|animacy=anim|Name\n\
             парикмахерская\tпарикмахерская\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             парикмахерская\tпарикмахерский\tADJF\tgender=fem|number=sing|case=nom|adj_form=full\n\
             имени\tимя\tNOUN\tgender=neut|number=sing|case=gent|animacy=inan\n\
             облицованы\tоблицевать\tPRTS\tnumber=plur|PRTS|past|pssv\n\
             плиткой\tплитка\tNOUN\tgender=fem|number=sing|case=ablt|animacy=inan\n\
             официальных\tофициальный\tADJF\tnumber=plur|case=gent|adj_form=full\n\
             поставщика\tпоставщик\tNOUN\tgender=masc|number=sing|case=gent|animacy=anim\n\
             домашнюю\tдомашний\tADJF\tgender=fem|number=sing|case=accs|adj_form=full\n\
             выездную\tвыездной\tADJF\tgender=fem|number=sing|case=accs|adj_form=full\n\
             формы\tформа\tNOUN\tgender=fem|number=plur|case=accs|animacy=inan\n",
        );

        let true_error = MorphosyntaxDocument::new("красивый машина", &lexicon);
        assert!(true_error
            .relations_by_kind(MorphosyntacticRelationKind::AttributiveAgreement)
            .any(MorphosyntacticRelation::is_confident_rejection));

        let secondary_case = MorphosyntaxDocument::new("тренерском посту", &lexicon);
        let relation = secondary_case
            .relations_by_kind(MorphosyntacticRelationKind::AttributiveAgreement)
            .next()
            .expect("secondary-case attributive relation");
        assert!(!relation.is_confident_rejection());

        for text in [
            "кочующим из",
            "другое и",
            "парикмахерская имени",
            "облицованы плиткой",
            "4 официальных поставщика",
            "домашнюю и выездную формы",
        ] {
            let document = MorphosyntaxDocument::new(text, &lexicon);
            assert!(document
                .relations_by_kind(MorphosyntacticRelationKind::AttributiveAgreement)
                .next()
                .is_none(), "{text}");
        }
    }

    #[test]
    fn pronoun_adjective_homonym_is_not_forced_into_attributive_agreement() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "это\tэто\tNPRO\tgender=neut|number=sing|case=nom\n\
             это\tэтот\tADJF\tgender=neut|number=sing|case=nom|adj_form=full|Apro\n\
             риск\tриск\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             этот\tэтот\tADJF\tgender=masc|number=sing|case=nom|adj_form=full|Apro\n\
             которых\tкоторый\tADJF\tnumber=plur|case=gen|adj_form=full|Apro|Subx\n\
             которые\tкоторый\tADJF\tnumber=plur|case=nom|adj_form=full|Apro|Subx\n\
             пользователи\tпользователь\tNOUN\tgender=masc|number=plur|case=nom|animacy=anim\n\
             государство\tгосударство\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n",
        );

        let identity = MorphosyntaxDocument::new("это риск", &lexicon);
        assert!(
            identity
                .relations_by_kind(MorphosyntacticRelationKind::AttributiveAgreement)
                .next()
                .is_none()
        );

        let demonstrative = MorphosyntaxDocument::new("этот риск", &lexicon);
        assert!(
            demonstrative
                .relations_by_kind(MorphosyntacticRelationKind::AttributiveAgreement)
                .any(|relation| !relation.is_confident_rejection())
        );

        for text in ["которых пользователи", "которые государство"] {
            let relative = MorphosyntaxDocument::new(text, &lexicon);
            assert!(
                relative
                    .relations_by_kind(MorphosyntacticRelationKind::AttributiveAgreement)
                    .next()
                    .is_none(),
                "{text}"
            );
        }
    }

    #[test]
    fn attributive_relations_prefer_proven_left_and_later_heads() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "в\tв\tPREP\t\n\
             большинстве\tбольшинство\tNOUN\tgender=neut|number=sing|case=prep|animacy=inan\n\
             своем\tсвой\tADJF\tgender=neut|number=sing|case=prep|adj_form=full|Apro\n\
             верования\tверование\tNOUN\tgender=neut|number=plur|case=nom|animacy=inan\n\
             полными\tполный\tADJF\tnumber=plur|case=ins|adj_form=full\n\
             грязи\tгрязь\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
             калошами\tкалоша\tNOUN\tgender=fem|number=plur|case=ins|animacy=inan\n\
             новый\tновый\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             проект\tпроект\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             команды\tкоманда\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
             красивый\tкрасивый\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             машина\tмашина\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );

        for (text, modifier, false_head) in [
            ("в большинстве своем верования", "своем", "верования"),
            ("полными грязи калошами", "полными", "грязи"),
        ] {
            let document = MorphosyntaxDocument::new(text, &lexicon);
            assert!(
                document
                    .relations_by_kind(MorphosyntacticRelationKind::AttributiveAgreement)
                    .all(|relation| {
                        !(relation.governor.token.text == modifier
                            && relation.dependent.token.text == false_head)
                    }),
                "{text}"
            );
        }

        let ordinary = MorphosyntaxDocument::new("новый проект команды", &lexicon);
        assert!(ordinary
            .relations_by_kind(MorphosyntacticRelationKind::AttributiveAgreement)
            .any(|relation| {
                relation.governor.token.text == "новый"
                    && relation.dependent.token.text == "проект"
                    && !relation.is_confident_rejection()
            }));

        let error = MorphosyntaxDocument::new("красивый машина", &lexicon);
        assert!(error
            .relations_by_kind(MorphosyntacticRelationKind::AttributiveAgreement)
            .any(MorphosyntacticRelation::is_confident_rejection));
    }

    #[test]
    fn attributive_relations_suppress_unresolved_names_and_predicative_instrumentals() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "разные\tразный\tADJF\tnumber=plur|case=nom|adj_form=full\n\
             везувии\tвезувий\tNOUN\tgender=masc|number=sing|case=loct|animacy=inan|Geox\n\
             последним\tпоследний\tADJF\tgender=masc|number=sing|case=ablt|adj_form=full\n\
             профессор\tпрофессор\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             спросил\tспросить\tVERB\tgender=masc|number=sing|tense=past|mood=ind\n\
             красивая\tкрасивый\tADJF\tgender=fem|number=sing|case=nom|adj_form=full\n\
             иван\tиван\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Name\n\
             красивый\tкрасивый\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             машина\tмашина\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );

        for text in ["разные Везувии", "Последним профессор спросил"] {
            let facts = LinguisticFactStore::new(text, &lexicon);
            assert!(
                facts
                    .agreement_graph()
                    .conflicts_by_kind(AgreementGraphEdgeKind::ModifierHead)
                    .next()
                    .is_none(),
                "{text}"
            );
        }

        for text in ["красивая Иван", "красивый машина"] {
            let facts = LinguisticFactStore::new(text, &lexicon);
            assert!(
                facts
                    .agreement_graph()
                    .conflicts_by_kind(AgreementGraphEdgeKind::ModifierHead)
                    .next()
                    .is_some(),
                "{text}"
            );
        }
    }

    #[test]
    fn full_participle_can_form_attributive_agreement_but_short_participle_cannot() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "прочитанный\tпрочитать\tPRTF\tgender=masc|number=sing|case=nom|tense=past|aspect=perf|voice=pass\n\
             прочитанная\tпрочитать\tPRTF\tgender=fem|number=sing|case=nom|tense=past|aspect=perf|voice=pass\n\
             прочитан\tпрочитать\tPRTS\tgender=masc|number=sing|tense=past|aspect=perf|voice=pass|adj_form=short\n\
             книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );

        let full = MorphosyntaxDocument::new("прочитанный книга", &lexicon);
        assert!(full
            .relations_by_kind(MorphosyntacticRelationKind::AttributiveAgreement)
            .any(MorphosyntacticRelation::is_confident_rejection));

        let short = MorphosyntaxDocument::new("прочитан книга", &lexicon);
        assert!(short
            .relations_by_kind(MorphosyntacticRelationKind::AttributiveAgreement)
            .next()
            .is_none());
    }
