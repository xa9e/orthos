    #[test]
    fn postpositive_participle_opening_comma_requires_bounded_expanded_phrase() {
        let r = rule(Detector::MissingCommaBeforePostpositiveParticipleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             прочитанная\tпрочитать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             вчера\tвчера\tADVB\tindecl\n\
             лежит\tлежать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );
        let missing = AnalysisContext::new("Книга прочитанная вчера, лежит", &morph);
        let issues = run_detector(&r, &ctx(&missing)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some(", "));
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::PunctuationConflict)
        );

        for clean in [
            "Книга, прочитанная вчера, лежит",
            "Книга прочитанная, лежит",
            "Книга прочитанная вчера лежит",
            "Книга прочитанная лежит, рядом",
        ] {
            let analysis = AnalysisContext::new(clean, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{clean}");
        }
    }

    #[test]
    fn postpositive_participle_closing_comma_requires_compatible_main_predicate() {
        let r = rule(Detector::MissingCommaAfterPostpositiveParticipleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             прочитанная\tпрочитать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             вчера\tвчера\tADVB\tindecl\n\
             лежит\tлежать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n\
             готовы\tготовый\tADJS\tADJS|number=plur\n",
        );
        let missing = AnalysisContext::new("Книга, прочитанная вчера лежит", &morph);
        let issues = run_detector(&r, &ctx(&missing)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some(", "));
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::PunctuationConflict)
        );

        for clean in [
            "Книга, прочитанная вчера, лежит",
            "Книга, прочитанная лежит",
            "Книга, прочитанная вчера готовы",
        ] {
            let analysis = AnalysisContext::new(clean, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{clean}");
        }
    }
    #[test]
    fn postpositive_participle_closing_comma_can_use_explicit_main_subject_pair() {
        let r = rule(Detector::MissingCommaAfterPostpositiveParticipleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "книгу\tкнига\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
             прочитанную\tпрочитать\tPRTF\tPRTF|gender=fem|number=sing|case=acc|adj_form=full|tense=past|voice=pass\n\
             вчера\tвчера\tADVB\tindecl\n\
             я\tя\tNPRO\tgender=masc|number=sing|case=nom|person=1\n\
             вернул\tвернуть\tVERB\tVERB|tran|gender=masc|number=sing|tense=past|mood=ind\n\
             студенты\tстудент\tNOUN\tnumber=plur|case=nom|animacy=anim\n",
        );
        let missing = AnalysisContext::new("Книгу, прочитанную вчера я вернул", &morph);
        let issues = run_detector(&r, &ctx(&missing)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some(", "));
        assert_eq!(&missing.text()[issues[0].span.start..issues[0].span.end], " ");

        for clean in [
            "Книгу, прочитанную вчера, я вернул",
            "Книгу, прочитанную я вернул",
            "Книгу, прочитанную вчера студенты вернул",
        ] {
            let analysis = AnalysisContext::new(clean, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{clean}");
        }
    }


    #[test]
    fn postpositive_participle_opening_comma_resolves_head_before_genitive_tail() {
        let r = rule(Detector::MissingCommaBeforePostpositiveParticipleBasic {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "рамка\tрамка\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             управления\tуправление\tNOUN\tgender=neut|number=sing|case=gen|animacy=inan\n\
             пересекающая\tпересекать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=pres|voice=actv\n\
             зависимости\tзависимость\tNOUN\tgender=fem|number=plur|case=acc|animacy=inan\n\
             остаётся\tоставаться\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );
        let analysis = AnalysisContext::new(
            "Рамка глагольного управления пересекающая зависимости, остаётся",
            &morph,
        );
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some(", "));
        assert_eq!(&analysis.text()[issues[0].span.start..issues[0].span.end], " ");
        let proof = issues[0].proof.as_ref().expect("punctuation proof");
        assert!(proof.facts().iter().any(|fact| {
            fact.key == "participle_head" && fact.value == "Рамка"
        }), "facts={:?}", proof.facts());
    }

    #[test]
    fn postpositive_participle_opening_comma_accepts_proven_separate_main_subject() {
        let r = rule(Detector::MissingCommaBeforePostpositiveParticipleBasic {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "письмом\tписьмо\tNOUN\tgender=neut|number=sing|case=ins|animacy=inan\n\
             написанным\tнаписать\tPRTF\tPRTF|gender=neut|number=sing|case=ins|adj_form=full|tense=past|voice=pass\n\
             вчера\tвчера\tADVB\tindecl\n\
             я\tя\tNPRO\tgender=masc|number=sing|case=nom|person=1\n\
             горжусь\tгордиться\tVERB\tVERB|intr|number=sing|person=1|tense=pres|mood=ind\n",
        );
        let analysis = AnalysisContext::new("Письмом написанным вчера, я горжусь", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some(", "));
    }

    #[test]
    fn postpositive_participle_opening_comma_abstains_on_ambiguous_head_and_other_clause() {
        let r = rule(Detector::MissingCommaBeforePostpositiveParticipleBasic {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "проект\tпроект\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             модуль\tмодуль\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             подготовленный\tподготовить\tPRTF\tPRTF|gender=masc|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             вчера\tвчера\tADVB\tindecl\n\
             опубликован\tопубликовать\tPRTS\tPRTS|gender=masc|number=sing|adj_form=short|tense=past|voice=pass\n\
             рамка\tрамка\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             управления\tуправление\tNOUN\tgender=neut|number=sing|case=gen|animacy=inan\n\
             пересекающая\tпересекать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=pres|voice=actv\n\
             зависимости\tзависимость\tNOUN\tgender=fem|number=plur|case=acc|animacy=inan\n\
             а\tа\tCONJ\tindecl\n\
             система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             работает\tработать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );
        for clean in [
            "Проект модуль подготовленный вчера, опубликован",
            "Рамка управления пересекающая зависимости, а система работает",
            "Проект вчера подготовленный модуль, опубликован",
        ] {
            let analysis = AnalysisContext::new(clean, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{clean}");
        }
    }

    #[test]
    fn coordinated_bare_participles_do_not_prove_expanded_phrase() {
        let opening = rule(Detector::MissingCommaBeforePostpositiveParticipleBasic {
            message: "x".into(),
        });
        let closing = rule(Detector::MissingCommaAfterPostpositiveParticipleBasic {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             прочитанная\tпрочитать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             обсуждённая\tобсудить\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             и\tи\tCONJ\tindecl\n\
             лежит\tлежать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );
        for (rule, text) in [
            (&opening, "Книга прочитанная и обсуждённая, лежит"),
            (&closing, "Книга, прочитанная и обсуждённая лежит"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn expanded_participle_punctuation_owns_preposed_adverbial_boundary() {
        let basic_opening = rule(Detector::MissingCommaBeforePostpositiveParticipleBasic {
            message: "x".into(),
        });
        let opening = rule(Detector::MissingCommaBeforePostpositiveParticipleExpanded {
            message: "x".into(),
        });
        let closing = rule(Detector::MissingCommaAfterPostpositiveParticipleExpanded {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             вчера\tвчера\tADVB\tindecl\n\
             прочитанная\tпрочитать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             студентом\tстудент\tNOUN\tgender=masc|number=sing|case=ins|animacy=anim\n\
             лежит\tлежать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );

        let text = "Книга вчера прочитанная студентом, лежит";
        let analysis = AnalysisContext::new(text, &morph);
        assert!(run_detector(&basic_opening, &ctx(&analysis)).unwrap().is_empty());
        let issues = run_detector(&opening, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some(", "));
        assert_eq!(&analysis.text()[issues[0].span.start..issues[0].span.end], " ");
        assert_eq!(issues[0].span.start, "Книга".len());

        let analysis = AnalysisContext::new("Книга, вчера прочитанная студентом лежит", &morph);
        let issues = run_detector(&closing, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some(", "));

        for clean in [
            "Книга, вчера прочитанная студентом, лежит",
            "Вчера прочитанная студентом книга лежит",
        ] {
            let analysis = AnalysisContext::new(clean, &morph);
            assert!(run_detector(&opening, &ctx(&analysis)).unwrap().is_empty(), "{clean}");
            assert!(run_detector(&closing, &ctx(&analysis)).unwrap().is_empty(), "{clean}");
        }
    }

    #[test]
    fn expanded_participle_punctuation_handles_modifier_with_leading_adverb() {
        let basic_opening = rule(Detector::MissingCommaBeforePostpositiveParticipleBasic {
            message: "x".into(),
        });
        let basic_closing = rule(Detector::MissingCommaAfterPostpositiveParticipleBasic {
            message: "x".into(),
        });
        let opening = rule(Detector::MissingCommaBeforePostpositiveParticipleExpanded {
            message: "x".into(),
        });
        let closing = rule(Detector::MissingCommaAfterPostpositiveParticipleExpanded {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             прочитанная\tпрочитать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             вчера\tвчера\tADVB\tindecl\n\
             и\tи\tCONJ\tindecl\n\
             подробно\tподробно\tADVB\tindecl\n\
             обсуждённая\tобсудить\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             сегодня\tсегодня\tADVB\tindecl\n\
             лежит\tлежать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );

        let opening_text = "Книга прочитанная вчера и подробно обсуждённая сегодня, лежит";
        let analysis = AnalysisContext::new(opening_text, &morph);
        assert!(run_detector(&basic_opening, &ctx(&analysis)).unwrap().is_empty());
        assert_eq!(run_detector(&opening, &ctx(&analysis)).unwrap().len(), 1);

        let closing_text = "Книга, прочитанная вчера и подробно обсуждённая сегодня лежит";
        let analysis = AnalysisContext::new(closing_text, &morph);
        assert!(run_detector(&basic_closing, &ctx(&analysis)).unwrap().is_empty());
        assert_eq!(run_detector(&closing, &ctx(&analysis)).unwrap().len(), 1);

        for (rule, text) in [
            (&opening, "Книга прочитанная вчера, лежит"),
            (&closing, "Книга, прочитанная вчера лежит"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn expanded_participle_punctuation_allows_clear_nested_prepositive_modifier() {
        let opening = rule(Detector::MissingCommaBeforePostpositiveParticipleExpanded {
            message: "x".into(),
        });
        let closing = rule(Detector::MissingCommaAfterPostpositiveParticipleExpanded {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             прочитанная\tпрочитать\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             давно\tдавно\tADVB\tindecl\n\
             приехавшим\tприехать\tPRTF\tPRTF|gender=masc|number=sing|case=ins|adj_form=full|tense=past|voice=actv\n\
             студентом\tстудент\tNOUN\tgender=masc|number=sing|case=ins|animacy=anim\n\
             лежит\tлежать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );

        let analysis = AnalysisContext::new(
            "Книга прочитанная давно приехавшим студентом, лежит",
            &morph,
        );
        assert_eq!(run_detector(&opening, &ctx(&analysis)).unwrap().len(), 1);

        let analysis = AnalysisContext::new(
            "Книга, прочитанная давно приехавшим студентом лежит",
            &morph,
        );
        assert_eq!(run_detector(&closing, &ctx(&analysis)).unwrap().len(), 1);
    }

    #[test]
    fn expanded_participle_punctuation_abstains_on_lexicalized_short_gerund_and_ambiguous_attachment() {
        let opening = rule(Detector::MissingCommaBeforePostpositiveParticipleExpanded {
            message: "x".into(),
        });
        let closing = rule(Detector::MissingCommaAfterPostpositiveParticipleExpanded {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             папка\tпапка\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             картошка\tкартошка\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             давно\tдавно\tADVB\tindecl\n\
             жареная\tжареный\tADJF\tADJF|gender=fem|number=sing|case=nom|adj_form=full\n\
             жареная\tжарить\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             прочитана\tпрочитать\tPRTS\tPRTS|gender=fem|number=sing|adj_form=short|tense=past|voice=pass\n\
             прочитав\tпрочитать\tGRND\tGRND|tense=past\n\
             подготовленная\tподготовить\tPRTF\tPRTF|gender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             лежит\tлежать\tVERB\tVERB|intr|number=sing|person=3|tense=pres|mood=ind\n",
        );

        for text in [
            "Давно жареная картошка лежит",
            "Картошка, давно жареная лежит",
            "Книга, давно прочитана лежит",
            "Книга, давно прочитав лежит",
            "Книга папка давно подготовленная, лежит",
            "Книга папка, давно подготовленная лежит",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&opening, &ctx(&analysis)).unwrap().is_empty(), "{text}");
            assert!(run_detector(&closing, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }
