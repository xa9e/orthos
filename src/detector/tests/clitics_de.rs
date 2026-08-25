    #[test]
    fn postpositive_de_requires_known_nonproper_host_and_blocks_name_continuation() {
        let rule = rule(Detector::PostpositiveDeHyphenBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
             говорил\tговорить\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite\n\
             маркиз\tмаркиз\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             шарль\tшарль\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Name\n\
             сад\tсад\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             де\tде\tPRCL\tindecl\n",
        );
        for (text, replacement) in [
            ("он де", "он-де"),
            ("говорил де", "говорил-де"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
            assert_eq!(issues[0].replacement.as_deref(), Some(replacement));
            assert!(issues[0].proof.as_ref().is_some_and(|proof| proof.is_actionable()));
        }
        for text in ["Шарль де", "маркиз де Сад", "неизвестныйхост де"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }
