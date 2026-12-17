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

    #[test]
    fn fused_ne_with_proven_short_passive_participle_is_split() {
        let r = rule(Detector::NegatedShortParticipleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "выполнена\tвыполнить\tPRTS\tgender=fem|number=sing|adj_form=short|tense=past|voice=pass\n",
        );
        let analysis = AnalysisContext::new("Работа невыполнена", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some("не выполнена"));
        assert!(issues[0].proof.as_ref().unwrap().is_actionable());
    }

    #[test]
    fn fused_ne_short_participle_abstains_without_unambiguous_short_passive_reading() {
        let r = rule(Detector::NegatedShortParticipleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "готова\tготовый\tADJF\tgender=fem|number=sing|adj_form=short\n\
             готова\tготовить\tPRTS\tgender=fem|number=sing|adj_form=short|voice=pass\n\
             прочитанная\tпрочитать\tPRTF\tgender=fem|number=sing|case=nom|adj_form=full|voice=pass\n\
             зависима\tзависеть\tPRTS\tgender=fem|number=sing|adj_form=short|voice=pass\n\
             независима\tнезависимый\tADJF\tgender=fem|number=sing|adj_form=short\n",
        );
        for text in ["Работа неготова", "Книга непрочитанная", "Система независима"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn doubled_n_is_removed_only_for_unique_short_passive_participle_candidate() {
        let r = rule(Detector::ShortParticipleSingleNBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "выполнена\tвыполнить\tPRTS\tgender=fem|number=sing|adj_form=short|tense=past|voice=pass\n",
        );
        let analysis = AnalysisContext::new("Работа выполненна", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some("выполнена"));
        assert!(issues[0].proof.as_ref().unwrap().is_actionable());
    }

    #[test]
    fn doubled_n_short_participle_rule_preserves_known_adjective_and_ambiguous_candidate() {
        let r = rule(Detector::ShortParticipleSingleNBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "воспитанна\tвоспитанный\tADJF\tgender=fem|number=sing|adj_form=short\n\
             воспитана\tвоспитать\tPRTS\tgender=fem|number=sing|adj_form=short|voice=pass\n\
             проверена\tпроверить\tPRTS\tgender=fem|number=sing|adj_form=short|voice=pass\n\
             проверена\tпроверенный\tADJF\tgender=fem|number=sing|adj_form=short\n\
             ценна\tценный\tADJF\tgender=fem|number=sing|adj_form=short\n",
        );
        for text in ["Девушка воспитанна", "Работа проверенна", "Книга ценна", "Форма страннна"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn short_participle_proof_tolerates_unvoiced_duplicate_but_requires_explicit_passive() {
        let r = rule(Detector::NegatedShortParticipleBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "выполнено\tвыполнить\tPRTS\tgender=neut|number=sing|adj_form=short|tense=past|voice=pass\n\
             выполнено\tвыполнить\tPRTS\tgender=neut|number=sing|adj_form=short|tense=past\n\
             решено\tрешить\tPRTS\tgender=neut|number=sing|adj_form=short|tense=past\n",
        );

        let proven = AnalysisContext::new("Задание невыполнено", &morph);
        assert_eq!(run_detector(&r, &ctx(&proven)).unwrap().len(), 1);

        let missing_voice = AnalysisContext::new("Задание нерешено", &morph);
        assert!(
            run_detector(&r, &ctx(&missing_voice)).unwrap().is_empty(),
            "missing passive evidence must suppress the rule"
        );
    }

    #[test]
    fn expanded_short_participle_handles_known_fused_participle_without_seed_duplication() {
        let seed = rule(Detector::NegatedShortParticipleBasic { message: "seed".into() });
        let expanded = rule(Detector::NegatedShortParticipleExpanded { message: "expanded".into() });
        let morph = MorphLexicon::parse_tsv(
            "проверен\tпроверить\tPRTS\tgender=masc|number=sing|adj_form=short|tense=past|voice=pass\n\
             непроверен\tпроверить\tPRTS\tgender=masc|number=sing|adj_form=short|tense=past|voice=pass\n",
        );
        let analysis = AnalysisContext::new("Документ непроверен", &morph);
        assert!(run_detector(&seed, &ctx(&analysis)).unwrap().is_empty());
        let issues = run_detector(&expanded, &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), Some("не проверен"));
    }

    #[test]
    fn expanded_short_participle_preserves_lexicalized_short_adjectives() {
        let expanded = rule(Detector::NegatedShortParticipleExpanded { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "зависим\tзависеть\tPRTS\tgender=masc|number=sing|adj_form=short|voice=pass\n\
             независим\tнезависимый\tADJF\tgender=masc|number=sing|adj_form=short\n\
             доступен\tдоступный\tADJF\tgender=masc|number=sing|adj_form=short\n\
             недоступен\tнедоступный\tADJF\tgender=masc|number=sing|adj_form=short\n",
        );
        for text in ["Сервис независим", "Сервис недоступен"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&expanded, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn expanded_full_participle_accepts_preposed_proven_dependencies_only() {
        let expanded = rule(Detector::NegatedParticiplePreposedDependencyExpanded {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "прочитанная\tпрочитать\tPRTF\tgender=fem|number=sing|case=nom|adj_form=full|tense=past|voice=pass\n\
             мной\tя\tNPRO\tnumber=sing|case=ins\n\
             до\tдо\tPREP\tindecl\n\
             конца\tконец\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
             книга\tкнига\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
             вчера\tвчера\tADVB\tindecl\n",
        );
        for text in ["Мной непрочитанная книга", "До конца непрочитанная книга"] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&expanded, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
            assert_eq!(issues[0].replacement.as_deref(), Some("не прочитанная"));
        }
        for text in [
            "Непрочитанная книга",
            "Вчера непрочитанная книга",
            "Мной непрочитанная до конца книга",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&expanded, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn short_participle_review_requires_the_same_passive_inflection_across_sources() {
        #[derive(Debug)]
        struct Fixture(MorphLexicon, bool);
        impl MorphAnalyzer for Fixture {
            fn analyze(&self, token: &str) -> Vec<MorphAnalysis> {
                self.0.analyze(token)
            }
            fn has_large_opencorpora(&self) -> bool {
                self.1
            }
        }
        let r = rule(Detector::ShortParticipleSingleNBasic { message: "x".into() });
        let raw = "выполнено\tвыполнить\tPRTS\tgender=neut|number=sing|adj_form=short|tense=past|voice=pass\t12\t34\topencorpora\n";
        let check = |external: &str, full: bool| {
            let lexicon = MorphLexicon::parse_tsv(&format!(
                "задание\tзадание\tNOUN\tnumber=sing|gender=neut|case=nom\t56\t78\topencorpora\n\
                 выполнено\tвыполнить\tPRTS\tgender=neut|number=sing|adj_form=short|tense=past\t1\t2\tproject.curated_morph_supplement\n\
                 {external}"
            ));
            let morph = Fixture(lexicon, full);
            let analysis = AnalysisContext::new("Задание выполненно.", &morph);
            run_detector(&r, &ctx(&analysis)).unwrap()
        };

        let issues = check(raw, true);
        assert_eq!(issues.len(), 1);
        assert!(issues[0].proof.as_ref().unwrap().is_review_only());
        assert!(check(raw, false).is_empty());
        assert!(check("", true).is_empty());
        for incompatible in [
            raw.replace("выполнить", "сделать"),
            raw.replace("voice=pass", "voice=act"),
            raw.replace("|voice=pass", ""),
            raw.replace("gender=neut", "gender=fem"),
            raw.replace("tense=past", "tense=pres"),
            raw.replace("PRTS", "ADJS"),
            raw.replace("opencorpora", "other"),
            format!("{raw}{}", raw.replace("\t12\t", "\t13\t")),
            format!("{raw}{}", raw.replace("\t34\t", "\t35\t")),
        ] {
            assert!(check(&incompatible, true).is_empty(), "{incompatible}");
        }
    }
