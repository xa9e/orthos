    #[test]
    fn negated_full_participle_with_proven_dependency_is_split() {
        let r = rule(Detector::NegatedParticipleDependentWordBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "непрочитанная\tнепрочитанный\tADJF\tgender=fem|number=sing|case=nom|adj_form=full\n\
             прочитанная\tпрочитать\tPRTF\tgender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             до\tдо\tPREP\tindecl\n\
             конца\tконец\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
             книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Непрочитанная до конца книга", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some("Не прочитанная"));
        assert!(issues[0].proof.as_ref().unwrap().is_actionable());
    }

    #[test]
    fn negated_participle_rule_requires_dependency_and_agreeing_head() {
        let r = rule(Detector::NegatedParticipleDependentWordBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "непрочитанная\tнепрочитанный\tADJF\tgender=fem|number=sing|case=nom|adj_form=full\n\
             прочитанная\tпрочитать\tPRTF\tgender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             до\tдо\tPREP\tindecl\n\
             конца\tконец\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
             книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             письмо\tписьмо\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n",
        );
        for text in [
            "Непрочитанная книга",
            "Непрочитанная до конца письмо",
            "Непрочитанная\nдо конца книга",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn negated_full_participle_with_instrumental_agent_is_split() {
        let r = rule(Detector::NegatedParticipleDependentWordBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "проверенный\tпроверить\tPRTF\tgender=masc|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             автором\tавтор\tNOUN\tgender=masc|number=sing|case=ins|animacy=anim\n\
             отчёт\tотчёт\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Непроверенный автором отчёт", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some("Не проверенный"));
        assert_eq!(
            issues[0].proof.as_ref().unwrap().facts()[1].value,
            "instrumental_agent"
        );
    }

    #[test]
    fn ambiguous_preposition_reading_is_proven_by_government_context() {
        let r = rule(Detector::NegatedParticipleDependentWordBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "выполненное\tвыполнить\tPRTF\tgender=neut|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             на\tна\tPREP\tcase=loc\n\
             на\tна\tPRCL\tindecl\n\
             уроке\tурок\tNOUN\tgender=masc|number=sing|case=loc|animacy=inan\n\
             задание\tзадание\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\n",
        );
        let analysis = AnalysisContext::new("Невыполненное на уроке задание", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some("Не выполненное"));
    }
