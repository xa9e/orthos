#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tokenize;
    use std::collections::{BTreeSet, HashSet};

    #[test]
    fn sentence_spans_skip_leading_whitespace_and_keep_final_fragment() {
        let spans = sentence_spans("  Привет. Пока");
        assert_eq!(
            spans,
            vec![SentenceSpan { start: 2, end: 15 }, SentenceSpan { start: 16, end: 24 }]
        );
    }

    #[test]
    fn sentence_spans_handle_abbreviations_and_ellipses() {
        let text = "В г. Алматы тихо... Потом начался дождь. См. также приложение.";
        let rendered = sentence_spans(text)
            .into_iter()
            .map(|span| text[span.start..span.end].to_string())
            .collect::<Vec<_>>();
        assert_eq!(
            rendered,
            vec![
                "В г. Алматы тихо...".to_string(),
                "Потом начался дождь.".to_string(),
                "См. также приложение.".to_string()
            ]
        );
    }

    #[test]
    fn sentence_spans_do_not_split_inside_nested_safe_zone_fragment() {
        let text = "Он оставил заметку (пример: «что делать?» внутри) и ушёл.";
        let rendered = sentence_spans(text)
            .into_iter()
            .map(|span| text[span.start..span.end].to_string())
            .collect::<Vec<_>>();
        assert_eq!(rendered, vec![text.to_string()]);
    }

    #[test]
    fn sentence_spans_split_after_closed_direct_speech_when_sentence_ends() {
        let text = "Он спросил: «Что делать?» Потом ушёл.";
        let rendered = sentence_spans(text)
            .into_iter()
            .map(|span| text[span.start..span.end].to_string())
            .collect::<Vec<_>>();
        assert_eq!(rendered, vec!["Он спросил: «Что делать?»".to_string(), "Потом ушёл.".to_string()]);
    }

    #[test]
    fn detects_marker_as_sentence_initial_after_opening_quote() {
        let tokens = tokenize("«Если придёшь, позвони».");
        let marker_idx = tokens.iter().position(|token| token.text == "Если").unwrap();
        assert!(is_sentence_initial(&tokens, marker_idx));
    }

    #[test]
    fn suppresses_inside_guillemets_and_parentheses() {
        let quoted = "Он спросил: «что делать?»";
        let parenthesized = "Пометка (если возможно).";
        let plain = "Я знаю что делать.";
        assert!(is_inside_quotes_or_parentheses(quoted, quoted.find("что").unwrap()));
        assert!(is_inside_quotes_or_parentheses(parenthesized, parenthesized.find("если").unwrap()));
        assert!(!is_inside_quotes_or_parentheses(plain, plain.find("что").unwrap()));
    }

    #[test]
    fn treats_potomu_chto_as_one_marker() {
        let tokens = tokenize("Он ушёл потому что устал.");
        let markers = HashSet::from(["потому что".to_string(), "что".to_string()]);
        let start_idx = tokens.iter().position(|token| token.text == "потому").unwrap();
        let what_idx = tokens.iter().position(|token| token.text == "что").unwrap();
        let matched = find_clause_marker(&tokens, start_idx, &markers).unwrap();
        assert_eq!(matched.canonical, "потому что");
        assert_eq!(matched.kind, ClauseMarkerKind::MultiwordSubordinator);
        assert!(find_clause_marker(&tokens, what_idx, &markers).is_none());
    }

    #[test]
    fn generic_multiword_markers_require_plain_whitespace() {
        let markers = HashSet::from(["так как".to_string(), "как".to_string()]);
        let compact = tokenize("Он ушёл так как устал.");
        let start_idx = compact.iter().position(|token| token.text == "так").unwrap();
        let marker = find_clause_marker(&compact, start_idx, &markers).unwrap();
        assert_eq!(marker.canonical, "так как");

        let punctuated = tokenize("Он ушёл так, как хотел.");
        let as_idx = punctuated.iter().position(|token| token.text == "как").unwrap();
        assert_eq!(find_clause_marker(&punctuated, as_idx, &markers).unwrap().canonical, "как");
    }

    #[test]
    fn extracts_parenthetical_and_direct_speech_spans_as_safe_zones() {
        let text = "Он сказал: «если сможешь — приходи» (если нет — напиши).";
        let quote_idx = text.find("сможешь").unwrap();
        let parenthetical_idx = text.rfind("если").unwrap();
        assert_eq!(direct_speech_spans(text).len(), 1);
        assert_eq!(parenthetical_spans(text).len(), 1);
        assert!(is_inside_punctuation_safe_zone(text, quote_idx));
        assert!(is_inside_punctuation_safe_zone(text, parenthetical_idx));

        let ascii_quotes = "\"если сможешь — приходи\"";
        let ascii_quote_idx = ascii_quotes.find("сможешь").unwrap();
        assert_eq!(direct_speech_spans(ascii_quotes).len(), 1);
        assert!(is_inside_punctuation_safe_zone(ascii_quotes, ascii_quote_idx));
    }

    #[test]
    fn document_api_caches_tokens_sentences_safe_zones_and_clause_boundaries() {
        let markers = HashSet::from(["что".to_string(), "потому что".to_string()]);
        let document = SyntaxDocument::with_clause_markers("Я знаю что он ушёл потому что устал.", &markers);
        assert_eq!(document.sentences().len(), 1);
        assert!(!document.tokens().is_empty());
        assert_eq!(document.safe_zones().len(), 0);
        let boundaries = document.clause_boundaries().collect::<Vec<_>>();
        assert_eq!(boundaries.len(), 2);
        assert!(boundaries.iter().all(|boundary| boundary.kind == ClauseBoundaryKind::BeforeMarker));
    }

    #[test]
    fn classifies_clause_boundary_for_actionable_marker() {
        let text = "Я знаю что он придёт.";
        let tokens = tokenize(text);
        let markers = HashSet::from(["что".to_string()]);
        let marker_idx = tokens.iter().position(|token| token.text == "что").unwrap();
        let marker = find_clause_marker(&tokens, marker_idx, &markers).unwrap();
        let boundary = clause_boundary_for_marker(text, &tokens, marker);
        assert_eq!(boundary.kind, ClauseBoundaryKind::BeforeMarker);
        assert!(boundary.confidence.is_actionable());
    }

    #[test]
    fn weak_relative_markers_are_not_actionable_for_comma_insertion() {
        let text = "Я видел дом который построили вчера.";
        let tokens = tokenize(text);
        let markers = HashSet::from(["который".to_string()]);
        let marker_idx = tokens.iter().position(|token| token.text == "который").unwrap();
        let marker = find_clause_marker(&tokens, marker_idx, &markers).unwrap();
        assert_eq!(marker.confidence, SyntaxConfidence::Weak);
        assert!(!should_report_missing_comma_before_clause_marker(text, &tokens, &marker));
    }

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
            group.modifiers.iter().map(|token| token.text).collect::<Vec<_>>() == vec!["Новый", "важный"]
                && group.head.text == "приказ"
                && group.is_actionable()
        }));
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
                && candidate.group.modifiers.iter().map(|token| token.text).collect::<Vec<_>>()
                    == vec!["новых"]
                && candidate.group.head.text == "дома"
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
                    && candidate.group.head.text == "дома"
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
    fn morphosyntax_document_exposes_preposition_case_government_conflict() {
        let lexicon = crate::morph::MorphLexicon::demo();
        let document = MorphosyntaxDocument::new("Согласно приказа, встреча перенесена.", &lexicon);

        let relation = document
            .relations_by_kind(MorphosyntacticRelationKind::PrepositionCaseGovernment)
            .find(|relation| relation.governor.token.text == "Согласно" && relation.dependent.token.text == "приказа")
            .expect("preposition government morphosyntactic relation");

        assert_eq!(relation.governor.role, MorphosyntacticRole::CaseGovernor);
        assert_eq!(relation.dependent.role, MorphosyntacticRole::GovernedNominal);
        assert!(relation.is_confident_rejection());
        assert_eq!(relation.constraint.explanation_label(), "government-conflict");
    }

    #[test]
    fn morphosyntax_document_uses_governing_component_inside_compound_numeral_phrase() {
        let lexicon = crate::morph::MorphLexicon::demo();
        let document = MorphosyntaxDocument::new("Сто двадцать два новых домов стояли рядом.", &lexicon);

        let relation = document
            .relations_by_kind(MorphosyntacticRelationKind::NumeralCaseNumberGovernment)
            .find(|relation| relation.governor.token.text == "два" && relation.dependent.token.text == "домов")
            .expect("compound numeral morphosyntactic relation");

        assert_eq!(relation.governor.role, MorphosyntacticRole::Quantifier);
        assert_eq!(relation.dependent.role, MorphosyntacticRole::QuantifiedHead);
        assert_eq!(relation.span.start, 0);
        assert_eq!(relation.constraint.explanation_label(), "quantity-conflict");
        assert!(relation.is_confident_rejection());
    }

}
