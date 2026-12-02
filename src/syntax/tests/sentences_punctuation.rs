    #[test]
    fn sentence_spans_skip_leading_whitespace_and_keep_final_fragment() {
        let spans = sentence_spans("  Привет. Пока");
        assert_eq!(
            spans,
            vec![SentenceSpan { start: 2, end: 15 }, SentenceSpan { start: 16, end: 24 }]
        );
    }


    #[test]
    fn markdown_wrapped_inline_link_with_lowercase_label_continues_sentence() {
        let text = "Подробности есть в каталоге и\n[документации](docs/guide.md).";
        let rendered = sentence_spans(text)
            .into_iter()
            .map(|span| text[span.start..span.end].to_string())
            .collect::<Vec<_>>();
        assert_eq!(rendered, vec![text.to_string()]);
    }

    #[test]
    fn markdown_inline_link_with_uppercase_label_can_start_new_sentence() {
        let text = "Первая строка\n[Документация](docs/guide.md).";
        let rendered = sentence_spans(text)
            .into_iter()
            .map(|span| text[span.start..span.end].to_string())
            .collect::<Vec<_>>();
        assert_eq!(
            rendered,
            vec![
                "Первая строка\n".to_string(),
                "[Документация](docs/guide.md).".to_string(),
            ]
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
    fn markdown_soft_wrap_does_not_start_new_sentence() {
        let text = "# Модель\n\nМоделировать управление надёжных прилагательных\nчерез общий pipeline. Следующее предложение.";
        let rendered = sentence_spans(text)
            .into_iter()
            .map(|span| text[span.start..span.end].to_string())
            .collect::<Vec<_>>();
        assert!(rendered.iter().any(|sentence| {
            sentence.contains("прилагательных\nчерез общий pipeline.")
        }));
        assert!(!rendered.iter().any(|sentence| sentence.starts_with("через общий")));
    }

    #[test]
    fn markdown_inline_code_terminal_does_not_split_sentence() {
        let text = "# Debug\n\nНе используйте случайные `println!` как контракт. Потом продолжайте.";
        let rendered = sentence_spans(text)
            .into_iter()
            .map(|span| text[span.start..span.end].to_string())
            .collect::<Vec<_>>();
        assert!(rendered.iter().any(|sentence| {
            sentence.contains("`println!` как контракт.")
        }));
        assert!(!rendered.iter().any(|sentence| sentence.starts_with("как контракт")));
    }

    #[test]
    fn plain_text_newline_before_lowercase_remains_sentence_boundary() {
        let text = "Первая строка\nвторая строка";
        let rendered = sentence_spans(text)
            .into_iter()
            .map(|span| text[span.start..span.end].to_string())
            .collect::<Vec<_>>();
        assert_eq!(rendered, vec!["Первая строка\n".to_string(), "вторая строка".to_string()]);
    }


    #[test]
    fn technical_semver_metadata_does_not_split_sentence() {
        let text = "Версия v1.2.3-rc.1+build.42 соответствует tag release/v1.2.3. Потом продолжаем.";
        let rendered = sentence_spans(text)
            .into_iter()
            .map(|span| text[span.start..span.end].to_string())
            .collect::<Vec<_>>();
        assert!(rendered.iter().any(|sentence| {
            sentence.contains("build.42 соответствует tag release/v1.2.3.")
        }), "{rendered:?}");
        assert!(!rendered.iter().any(|sentence| sentence.starts_with("42 соответствует")));
    }

    #[test]
    fn explicit_question_operator_is_not_a_sentence_boundary() {
        let text = "В Rust пользуются оператором ?, если тип подходит.";
        assert_eq!(sentence_spans(text), vec![SentenceSpan { start: 0, end: text.len() }]);
        let question = "Это оператор? Затем проверим.";
        assert_eq!(sentence_spans(question).len(), 2);
        let spaced_question = "Это оператор ? Затем проверим.";
        assert_eq!(sentence_spans(spaced_question).len(), 2);
    }
