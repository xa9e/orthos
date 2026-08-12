    #[test]
    fn extracts_preposition_government_candidates() {
        let tokens = tokenize("Согласно приказа, встреча перенесена.");
        let prepositions = BTreeSet::from(["согласно".to_string()]);
        let candidates = preposition_government_candidates(&tokens, &prepositions);

        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].kind, SyntaxRelationKind::PrepositionGovernment);
        assert_eq!(candidates[0].left.text, "Согласно");
        assert_eq!(candidates[0].right.text, "приказа");
    }


    #[test]
    fn extracts_numeral_noun_candidates() {
        let tokens = tokenize("Два дома стоят рядом.");
        let candidates = adjacent_numeral_noun_candidates(&tokens);

        assert!(candidates
            .iter()
            .any(|candidate| candidate.kind == SyntaxRelationKind::NumeralNoun
                && candidate.left.text == "Два"
                && candidate.right.text == "дома"));
    }

    #[test]
    fn extracts_typed_nominal_group_candidates_with_multiple_modifiers() {
        let tokens = tokenize("Новый важный приказ вступил в силу.");
        let groups = short_nominal_group_candidates(&tokens, 3);

        assert!(groups.iter().any(|group| {
            group.modifiers.iter().map(|slot| slot.token.text).collect::<Vec<_>>() == vec!["Новый", "важный"]
                && group.head.token.text == "приказ"
                && group.is_actionable()
        }));
        let group = groups
            .iter()
            .find(|group| {
                group.modifiers.iter().map(|slot| slot.token.text).collect::<Vec<_>>()
                    == vec!["Новый", "важный"]
                    && group.head.token.text == "приказ"
            })
            .expect("typed two-modifier nominal group");
        assert_eq!(
            group
                .modifiers
                .iter()
                .map(|slot| slot.token_index.get())
                .collect::<Vec<_>>(),
            vec![0, 2]
        );
        assert_eq!(group.head.token_index.get(), 4);
    }

    #[test]
    fn resolved_nominal_group_projects_surface_homonym_to_head_role() {

        let tokens = tokenize("важную встречу");
        let group = nominal_group_from_start(&tokens, 0, 1).expect("structural nominal group");
        let morph = crate::morph::MorphLexicon::parse_tsv(
            "важную\tважный\tADJ\tgender=fem|number=sing|case=acc|adj_form=full|degree=pos\n\
             встречу\tвстреча\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             встречу\tвстретить\tVERB\tnumber=sing|person=1|tense=futr|verb_form=finite\n",
        );
        let resolved = resolve_nominal_group_roles(group, &|token_index| {
            morph.analyze(tokens[token_index].text)
        })
        .expect("nominal roles resolve");

        assert_eq!(resolved.modifiers().len(), 1);
        assert!(resolved.modifiers()[0]
            .analyses()
            .iter()
            .all(|analysis| analysis.pos == crate::morph::PartOfSpeech::Adjective));
        assert_eq!(resolved.head().analyses().len(), 1);
        assert_eq!(
            resolved.head().analyses()[0].pos,
            crate::morph::PartOfSpeech::Noun
        );
        assert_eq!(resolved.head().structural().token.text, "встречу");
    }

    #[test]
    fn extracts_short_nominal_group_relation_candidates() {
        let prep_tokens = tokenize("Согласно новому приказа, встреча перенесена.");
        let prepositions = BTreeSet::from(["согласно".to_string()]);
        let prep_candidates = preposition_nominal_group_candidates(&prep_tokens, &prepositions);
        assert!(prep_candidates.iter().any(|candidate| {
            candidate.kind == SyntaxRelationKind::PrepositionNominalGroup
                && candidate.left.text == "Согласно"
                && candidate.right.text == "приказа"
        }));

        let quantity_tokens = tokenize("Два новых дома стояли рядом.");
        let quantity_candidates = numeral_nominal_group_candidates(&quantity_tokens);
        assert!(quantity_candidates.iter().any(|candidate| {
            candidate.kind == SyntaxRelationKind::NumeralNominalGroup
                && candidate.left.text == "Два"
                && candidate.right.text == "дома"
        }));
    }


    #[test]
    fn extracts_compound_numeral_nominal_group_candidates() {
        let tokens = tokenize("Двадцать два новых дома стояли рядом.");
        let candidates = compound_numeral_nominal_group_candidates(&tokens, 3, 3);

        assert!(candidates.iter().any(|candidate| {
            candidate
                .numeral_phrase
                .tokens
                .iter()
                .map(|token| token.text)
                .collect::<Vec<_>>()
                == vec!["Двадцать", "два"]
                && candidate.group.modifiers.iter().map(|slot| slot.token.text).collect::<Vec<_>>()
                    == vec!["новых"]
                && candidate.group.head.token.text == "дома"
                && candidate.is_actionable()
        }));
    }

    #[test]
    fn extracts_typed_numeral_component_slots() {
        let tokens = tokenize("Сто двадцать два новых дома стояли рядом.");
        let candidates = compound_numeral_nominal_group_candidates(&tokens, 3, 3);

        let candidate = candidates
            .iter()
            .find(|candidate| {
                candidate
                    .numeral_phrase
                    .tokens
                    .iter()
                    .map(|token| token.text)
                    .collect::<Vec<_>>()
                    == vec!["Сто", "двадцать", "два"]
                    && candidate.group.head.token.text == "дома"
            })
            .expect("three-component numeral phrase candidate");

        let classes = candidate
            .numeral_phrase
            .components
            .iter()
            .map(|slot| slot.component_class)
            .collect::<Vec<_>>();
        assert_eq!(
            classes,
            vec![
                NumeralComponentClass::Hundred,
                NumeralComponentClass::Decade,
                NumeralComponentClass::UnitPaucal
            ]
        );
        assert_eq!(
            candidate.numeral_phrase.governing_component().unwrap().token.text,
            "два"
        );
    }


    #[test]
    fn preposition_government_prefers_maximal_plausible_nominal_group() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "в\tв\tPREP\t\n\
             северном\tсеверн\tNOUN\tgender=masc|number=sing|case=ins\n\
             северном\tсеверный\tADJ\tgender=masc|number=sing|case=prep\n\
             дивизионе\tдивизион\tNOUN\tgender=masc|number=sing|case=prep\n\
             согласно\tсогласно\tPREP\t\n\
             новому\tновый\tADJ\tgender=masc|number=sing|case=dat\n\
             приказа\tприказ\tNOUN\tgender=masc|number=sing|case=gen\n\
             дальнейшем\tдальнейшее\tNOUN\tgender=neut|number=sing|case=prep\n\
             дальнейшем\tдальнейший\tADJ\tgender=neut|number=sing|case=prep\n\
             старая\tстарый\tADJ\tgender=fem|number=sing|case=nom\n\
             крыша\tкрыша\tNOUN\tgender=fem|number=sing|case=nom\n",
        );

        let valid = MorphosyntaxDocument::new("в северном дивизионе", &lexicon);
        let valid_relations = valid
            .relations_by_kind(MorphosyntacticRelationKind::PrepositionCaseGovernment)
            .collect::<Vec<_>>();
        assert_eq!(valid_relations.len(), 1);
        assert_eq!(valid_relations[0].dependent.token.text, "дивизионе");
        assert!(!valid_relations[0].is_confident_rejection());

        let fixed = MorphosyntaxDocument::new("в дальнейшем старая крыша", &lexicon);
        let fixed_relations = fixed
            .relations_by_kind(MorphosyntacticRelationKind::PrepositionCaseGovernment)
            .collect::<Vec<_>>();
        assert!(fixed_relations.is_empty());

        let invalid = MorphosyntaxDocument::new("согласно новому приказа", &lexicon);
        let invalid_relations = invalid
            .relations_by_kind(MorphosyntacticRelationKind::PrepositionCaseGovernment)
            .collect::<Vec<_>>();
        assert_eq!(invalid_relations.len(), 1);
        assert_eq!(invalid_relations[0].dependent.token.text, "приказа");
        assert!(invalid_relations[0].is_confident_rejection());
    }

    #[test]
    fn preposition_government_stops_at_nominal_and_service_boundaries() {
        let lexicon = crate::morph::MorphLexicon::parse_tsv(
            "после\tпосле\tPREP\t\n\
             этого\tэто\tNPRO\tgender=neut|number=sing|case=gen\n\
             этого\tэтот\tADJF\tgender=neut|number=sing|case=gen|adj_form=full\n\
             убийца\tубийца\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             при\tпри\tPREP\t\n\
             этом\tэто\tNPRO\tgender=neut|number=sing|case=prep\n\
             этом\tэтот\tADJF\tgender=neut|number=sing|case=prep|adj_form=full\n\
             рост\tрост\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             перед\tперед\tPREP\t\n\
             военные\tвоенный\tADJF\tnumber=plur|case=nom|adj_form=full\n\
             военные\tвоенный\tNOUN\tgender=masc|number=plur|case=nom|animacy=anim\n\
             согласно\tсогласно\tPREP\t\n\
             одной\tодин\tADJF\tgender=fem|number=sing|case=dat|adj_form=full\n\
             из\tиз\tPREP\t\n\
             из\tиза\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim|Name\n\
             версий\tверсия\tNOUN\tgender=fem|number=plur|case=gen|animacy=inan\n\
             за\tза\tPREP\t\n\
             национальную\tнациональный\tADJF\tgender=fem|number=sing|case=acc|adj_form=full\n\
             сборную\tсборная\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             сборную\tсборный\tADJF\tgender=fem|number=sing|case=acc|adj_form=full\n\
             Новой\tновый\tADJF\tgender=fem|number=sing|case=gen|adj_form=full\n\
             Зеландии\tЗеландия\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan|Geox\n\
             по\tпо\tPREP\t\n\
             команды\tкоманда\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
             первой\tпервый\tADJF\tAnum|gender=fem|number=sing|case=ins|adj_form=full\n\
             мировой\tмировой\tADJF\tgender=fem|number=sing|case=ins|adj_form=full\n\
             мировой\tмировой\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             которых\tкоторый\tADJF\tApro|Subx|number=plur|case=prep|adj_form=full\n\
             читатель\tчитатель\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             у\tу\tPREP\t\n\
             всех\tвесь\tADJF\tApro|Subx|number=plur|case=gen|adj_form=full\n\
             всех\tвесь\tADJF\tApro|Subx|number=plur|case=acc|adj_form=full\n\
             одинаковые\tодинаковый\tADJF\tnumber=plur|case=nom|adj_form=full\n\
             чувства\tчувство\tNOUN\tgender=neut|number=plur|case=nom|animacy=inan\n\
             чувства\tчувство\tNOUN\tgender=neut|number=plur|case=acc|animacy=inan\n\
             чувства\tчувство\tNOUN\tgender=neut|number=sing|case=gen|animacy=inan\n\
             от\tот\tPREP\t\n\
             продаваемой\tпродавать\tPRTF\tgender=fem|number=sing|case=gen|PRTF|pres|pssv\n\
             продаваемой\tпродавать\tPRTF\tgender=fem|number=sing|case=dat|PRTF|pres|pssv\n\
             Штатам\tштат\tNOUN\tgender=masc|number=plur|case=dat|animacy=inan\n\
             электроэнергии\tэлектроэнергия\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n",
        );

        for (text, expected_head) in [
            ("после этого убийца", "этого"),
            ("при этом рост", "этом"),
            ("за национальную сборную Новой Зеландии", "сборную"),
        ] {
            let document = MorphosyntaxDocument::new(text, &lexicon);
            let relations = document
                .relations_by_kind(MorphosyntacticRelationKind::PrepositionCaseGovernment)
                .collect::<Vec<_>>();
            assert_eq!(relations.len(), 1, "{text}: {relations:#?}");
            assert_eq!(relations[0].dependent.token.text, expected_head, "{text}");
            assert!(!relations[0].is_confident_rejection(), "{text}");
        }

        for text in [
            "перед этим военные",
            "согласно одной из версий",
            "перед первой мировой",
            "в которых читатель",
            "у всех одинаковые чувства",
            "от продаваемой Штатам электроэнергии",
        ] {
            let document = MorphosyntaxDocument::new(text, &lexicon);
            assert!(document
                .relations_by_kind(MorphosyntacticRelationKind::PrepositionCaseGovernment)
                .all(|relation| !relation.is_confident_rejection()), "{text}");
        }

        let actual_error = MorphosyntaxDocument::new("по команды", &lexicon);
        let relation = actual_error
            .relations_by_kind(MorphosyntacticRelationKind::PrepositionCaseGovernment)
            .next()
            .expect("case-government relation");
        assert_eq!(relation.dependent.token.text, "команды");
        assert!(relation.is_confident_rejection());
    }
