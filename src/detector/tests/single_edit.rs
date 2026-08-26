    fn single_substitution_rule() -> Rule {
        rule(Detector::CyrillicSingleSubstitution {
            message: "single substitution".into(),
        })
    }

    #[test]
    fn single_substitution_detects_vowels_pairs_and_preserves_title_case() {
        let rule = single_substitution_rule();
        let morph = MorphLexicon::demo();
        for (text, replacement) in [
            ("сабака", "собака"),
            ("праграмма", "программа"),
            ("Сабака лает.", "Собака"),
            ("сопака", "собака"),
            ("афтор", "автор"),
            ("кника", "книга"),
            ("горот", "город"),
            ("мажина", "машина"),
            ("ресультат", "результат"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(replacement), "{text}");
            assert_eq!(
                issues[0].proof.as_ref().map(|proof| proof.kind()),
                Some(DiagnosticProofKind::LexicalConflict),
                "{text}"
            );
        }
    }

    #[test]
    fn single_substitution_reports_ambiguity_without_autofix() {
        let rule = single_substitution_rule();
        let morph = MorphLexicon::parse_tsv(
            "собака\tсобака\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             себака\tсебака\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n",
        );
        let analysis = AnalysisContext::new("сабака", &morph);
        let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement, None);
        let proof = issues[0].proof.as_ref().expect("lexical proof");
        let expected = &proof.conflict().expect("conflict").expected;
        assert!(expected.contains(&"собака".to_owned()));
        assert!(expected.contains(&"себака".to_owned()));
    }

    #[test]
    fn single_substitution_ignores_known_names_code_identifiers_and_uppercase() {
        let rule = single_substitution_rule();
        let morph = MorphLexicon::demo();
        for text in [
            "собака",
            "мосте",
            "дом Сабака",
            "`сабака`",
            "сабака_id",
            "САБАКА",
            "СабаКа",
            "завершаться",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(
                run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(),
                "{text}"
            );
        }
    }

    #[test]
    fn single_substitution_does_not_expand_into_general_edit_distance() {
        let rule = single_substitution_rule();
        let morph = MorphLexicon::demo();
        for text in ["мобака", "сбака", "соабка", "собакка"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(
                run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(),
                "{text}"
            );
        }
        assert!(safe_single_substitution("сабака", "собака"));
        assert!(safe_single_substitution("сопака", "собака"));
        assert!(!safe_single_substitution("синей", "синий"));
        assert!(!safe_single_substitution("команды", "команда"));
        assert!(!safe_single_substitution("мобака", "собака"));
        assert!(!safe_single_substitution("сбака", "собака"));
    }
