    #[test]
    fn attributive_relations_require_proven_modifier_roles_in_inverted_contexts() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "всем\tвесь\tADJF\tnumber=plur|case=dat|adj_form=full|Apro|Subx\n\
             удачи\tудача\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
             такие\tтакой\tADJF\tnumber=plur|case=nom|adj_form=full|Apro\n\
             красивые\tкрасивый\tADJF\tnumber=plur|case=nom|adj_form=full\n\
             бродский\tбродский\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Surn\n\
             терпеть\tтерпеть\tINFN\tverb_form=infinitive|aspect=impf\n\
             трояков\tтрояк\tNOUN\tgender=masc|number=plur|case=gen|animacy=inan\n\
             оставался\tоставаться\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|aspect=impf|intr\n\
             невозмутимым\tневозмутимый\tADJF\tgender=masc|number=sing|case=ablt|adj_form=full\n\
             гриша\tгриша\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Name\n\
             похвалила\tпохвалить\tVERB\tgender=fem|number=sing|tense=past|verb_form=finite|aspect=perf|tran\n\
             нестерпимую\tнестерпимый\tADJF\tgender=fem|number=sing|case=acc|adj_form=full\n\
             красивую\tкрасивый\tADJF\tgender=fem|number=sing|case=acc|adj_form=full\n\
             преподавательница\tпреподавательница\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             чём\tчто\tNPRO\tgender=neut|number=sing|case=loct\n\
             интересном\tинтересный\tADJF\tgender=neut|number=sing|case=loct|adj_form=full\n\
             леннарт\tленнарт\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Name\n\
             рассказал\tрассказать\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|aspect=perf|tran\n\
             святые\tсвятой\tADJF\tnumber=plur|case=nom|adj_form=full|Subx\n\
             джаза\tджаз\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
             обычным\tобычный\tADJF\tnumber=plur|case=dat|adj_form=full\n\
             концевыми\tконцевой\tADJF\tnumber=plur|case=ablt|adj_form=full\n\
             пластинкам\tпластинка\tNOUN\tgender=fem|number=plur|case=dat|animacy=inan\n",
        );

        for text in [
            "Всем удачи",
            "Такие Бродский терпеть не мог",
            "всем трояков",
            "оставался невозмутимым Гриша",
            "похвалила Нестерпимую преподавательница",
            "о чём интересном Леннарт рассказал",
            "святые джаза",
        ] {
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

        for text in [
            "красивые Бродский",
            "похвалила красивую преподавательница",
            "обычным концевыми пластинкам",
        ] {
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
    fn preposition_groups_stop_at_substantivized_and_fixed_complements() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "у\tу\tPREP\t\n\
             всех\tвесь\tADJF\tnumber=plur|case=gen|adj_form=full|Apro|Subx\n\
             людей\tчеловек\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\n\
             деньги\tденьги\tNOUN\tgender=fem|number=plur|case=acc|animacy=inan\n\
             все\tвесь\tADJF\tnumber=plur|case=nom|adj_form=full|Apro\n\
             в\tв\tPREP\t\n\
             общем\tобщий\tADJF\tgender=neut|number=sing|case=loct|adj_form=full\n\
             кладу\tклад\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n\
             к\tк\tPREP\t\n\
             новый\tновый\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n\
             дому\tдом\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n",
        );

        for text in ["у всех деньги", "В общем кладу"] {
            let facts = LinguisticFactStore::new(text, &lexicon);
            assert!(
                facts
                    .government_frames()
                    .iter()
                    .filter(|frame| frame.kind == GovernmentFrameKind::Preposition)
                    .all(|frame| !frame.is_conflict()),
                "{text}"
            );
        }

        let agreeing_group = LinguisticFactStore::new("у всех людей", &lexicon);
        assert!(agreeing_group.morphosyntax().relations_by_kind(
            MorphosyntacticRelationKind::PrepositionCaseGovernment
        ).any(|relation| relation.dependent.token.text == "людей" && !relation.is_confident_rejection()));

        let text = "у все деньги";
        let facts = LinguisticFactStore::new(text, &lexicon);
        assert!(
            facts
                .government_frames()
                .iter()
                .any(|frame| frame.kind == GovernmentFrameKind::Preposition && frame.is_conflict()),
            "{text}"
        );
    }

    #[test]
    fn adjective_government_is_not_misclassified_as_modifier_agreement() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "равноценные\tравноценный\tADJF\tnumber=plur|case=nom|adj_form=full\n\
             истребителям\tистребитель\tNOUN\tgender=masc|number=plur|case=dat|animacy=inan\n\
             истребители\tистребитель\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n\
             красивые\tкрасивый\tADJF\tnumber=plur|case=nom|adj_form=full\n",
        );

        let governed = LinguisticFactStore::new("равноценные истребителям", &lexicon);
        assert!(governed
            .agreement_graph()
            .conflicts_by_kind(AgreementGraphEdgeKind::ModifierHead)
            .next()
            .is_none());

        let modifier = LinguisticFactStore::new("равноценные истребители", &lexicon);
        assert!(modifier
            .morphosyntax()
            .relations_by_kind(MorphosyntacticRelationKind::AttributiveAgreement)
            .any(|relation| !relation.is_confident_rejection()));

        let true_error = LinguisticFactStore::new("красивые истребителям", &lexicon);
        assert!(true_error
            .agreement_graph()
            .conflicts_by_kind(AgreementGraphEdgeKind::ModifierHead)
            .next()
            .is_some());
    }

    #[test]
    fn distributive_period_is_not_misclassified_as_modifier_agreement() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "каждые\tкаждый\tADJF\tnumber=plur|case=nom|adj_form=full|Apro\n\
             полгода\tполгода\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n\
             событие\tсобытие\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n\
             события\tсобытие\tNOUN\tgender=neut|number=plur|case=nom|animacy=inan\n",
        );

        let period = LinguisticFactStore::new("каждые полгода", &lexicon);
        assert!(period
            .agreement_graph()
            .conflicts_by_kind(AgreementGraphEdgeKind::ModifierHead)
            .next()
            .is_none());

        let true_error = LinguisticFactStore::new("каждые событие", &lexicon);
        assert!(true_error
            .agreement_graph()
            .conflicts_by_kind(AgreementGraphEdgeKind::ModifierHead)
            .next()
            .is_some());

        let ordinary = LinguisticFactStore::new("каждые события", &lexicon);
        assert!(ordinary
            .morphosyntax()
            .relations_by_kind(MorphosyntacticRelationKind::AttributiveAgreement)
            .any(|relation| !relation.is_confident_rejection()));
    }

    #[test]
    fn preposed_partitive_dependent_is_not_modifier_agreement() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "таких\tтакой\tADJF\tnumber=plur|case=gen|adj_form=full|Apro\n\
             такие\tтакой\tADJF\tnumber=plur|case=nom|adj_form=full|Apro\n\
             красивых\tкрасивый\tADJF\tnumber=plur|case=gen|adj_form=full\n\
             большинство\tбольшинство\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n\
             событие\tсобытие\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n",
        );

        for text in ["таких большинство", "красивых большинство"] {
            let facts = LinguisticFactStore::new(text, &lexicon);
            assert!(facts
                .agreement_graph()
                .conflicts_by_kind(AgreementGraphEdgeKind::ModifierHead)
                .next()
                .is_none(), "{text}");
        }

        for text in ["такие большинство", "таких событие"] {
            let facts = LinguisticFactStore::new(text, &lexicon);
            assert!(facts
                .agreement_graph()
                .conflicts_by_kind(AgreementGraphEdgeKind::ModifierHead)
                .next()
                .is_some(), "{text}");
        }
    }

#[test]
fn bounded_modifier_projection_resolves_substantivized_noun_homonym_by_head_agreement() {
    let morph = crate::morph::MorphLexicon::parse_tsv(
        "молодых\tмолодая\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\n\
         молодых\tмолодой\tADJF\tnumber=plur|case=gen|adj_form=full\n\
         женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\n",
    );
    let tokens = tokenize("молодых женщин");
    let head = project_proven_attributive_head_analyses(
        &tokens[2],
        morph.analyze(tokens[2].text),
    );
    let modifier = project_bounded_attributive_modifier_analyses(
        &tokens[0],
        morph.analyze(tokens[0].text),
        &head,
    );
    assert!(!modifier.is_empty());
    assert!(modifier.iter().all(|analysis| analysis.lemma == "молодой"));
    assert!(modifier
        .iter()
        .all(|analysis| analysis.pos == crate::morph::PartOfSpeech::Adjective));
}

#[test]
fn nested_genitive_is_an_alternative_only_in_a_local_nominal_chain() {
    let morph = crate::morph::MorphLexicon::parse_tsv(concat!(
        "пример\tпример\tNOUN\tmasc|sing|nomn|inan\n",
        "пример\tпример\tNOUN\tmasc|sing|accs|inan\n",
        "пример\tпримереть\tVERB\tmasc|sing|past|intr\n",
        "переменных\tпеременный\tADJF\tQual|plur|gent\n",
        "переменных\tпеременный\tADJF\tQual|plur|accs|anim\n",
        "переменных\tпеременный\tADJF\tQual|plur|loct\n",
        "окружения\tокружение\tNOUN\tneut|sing|gent|inan\n",
        "окружения\tокружение\tNOUN\tneut|plur|nomn|inan\n",
        "окружения\tокружение\tNOUN\tneut|plur|accs|inan\n",
        "окружение\tокружение\tNOUN\tneut|sing|nomn|inan\n",
        "окружений\tокружение\tNOUN\tneut|plur|gent|inan\n",
        "этих\tэтот\tADJF\tApro|plur|gent\n",
        "проверил\tпроверить\tVERB\tmasc|sing|past|tran\n",
    ));
    let has_conflict = |text: &str| {
        let facts = LinguisticFactStore::new(text, &morph);
        facts.agreement_graph().conflicts_by_kind(AgreementGraphEdgeKind::ModifierHead).next().is_some()
    };
    assert!(!has_conflict("пример переменных окружения"));
    // An agreeing genitive plural phrase must still be represented.
    let facts = LinguisticFactStore::new("пример переменных окружений", &morph);
    assert!(facts.morphosyntax().relations_by_kind(
        MorphosyntacticRelationKind::AttributiveAgreement
    ).next().is_some());
    for text in [
        "пример переменных окружение",
        "пример этих окружения",
        "проверил переменных окружения",
        "переменных окружения",
    ] {
        assert!(has_conflict(text), "{text}");
    }
}
