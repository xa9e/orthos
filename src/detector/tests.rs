#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::{Domain, Examples, Level, RuleStatus, Severity};
    use crate::morph::{MorphAnalysis, MorphAnalyzer, MorphLexicon};
    use crate::syntax::DiagnosticProofKind;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Debug)]
    struct CountingMorphAnalyzer {
        inner: MorphLexicon,
        calls: AtomicUsize,
    }

    impl CountingMorphAnalyzer {
        fn demo() -> Self {
            Self {
                inner: MorphLexicon::demo(),
                calls: AtomicUsize::new(0),
            }
        }

        fn calls(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }
    }

    impl MorphAnalyzer for CountingMorphAnalyzer {
        fn analyze(&self, token: &str) -> Vec<MorphAnalysis> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.inner.analyze(token)
        }
    }

    fn rule(detector: Detector) -> Rule {
        Rule {
            id: "T".to_string(),
            title: "T".to_string(),
            domain: Domain::Grammar,
            level: Level::Basic,
            status: RuleStatus::Implemented,
            severity: Severity::Warning,
            source_refs: Vec::new(),
            rationale: None,
            explanation: None,
            suggestion: None,
            requires: Vec::new(),
            tags: Vec::new(),
            rule_family: None,
            confidence: None,
            false_positive_risk: None,
            pattern: None,
            constraints: Vec::new(),
            exceptions: Vec::new(),
            evidence: Vec::new(),
            supersedes: Vec::new(),
            related_rules: Vec::new(),
            implementation_notes: None,
            examples: Examples::default(),
            detector,
        }
    }

    fn ctx<'a>(analysis: &'a AnalysisContext<'a>) -> DetectorContext<'a> {
        DetectorContext::new(analysis)
    }

    #[test]
    fn analysis_context_caches_token_views() {
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("Привет, мир", &morph);

        assert!(!analysis.summary().tokens_cached);
        let first = analysis.tokens().as_ptr();
        let second = analysis.tokens().as_ptr();
        assert_eq!(first, second);
        assert!(analysis.summary().tokens_cached);

        let words = analysis.word_tokens();
        assert_eq!(words.len(), 2);
        assert!(analysis.summary().word_tokens_cached);
        assert!(!analysis.summary().morphosyntax_cached);

        let first_morphosyntax = analysis.morphosyntax() as *const _;
        let second_morphosyntax = analysis.morphosyntax() as *const _;
        assert_eq!(first_morphosyntax, second_morphosyntax);
        assert!(analysis.summary().morphosyntax_cached);
    }

    #[test]
    fn analysis_context_reuses_morph_analysis_per_surface_token() {
        let morph = CountingMorphAnalyzer::demo();
        let analysis = AnalysisContext::new("согласно приказа согласно приказа", &morph);

        let _ = analysis.fact_store();
        let after_fact_store = morph.calls();
        let _ = analysis.morphosyntax();

        assert_eq!(after_fact_store, 2);
        assert_eq!(morph.calls(), after_fact_store);
    }

    #[test]
    fn detects_tsya_contexts() {
        let r = rule(Detector::TsyaHeuristic {
            infinitive_triggers: vec!["надо".into()],
            finite_subjects: vec!["он".into()],
            message: "x".into(),
        });
        let text = "надо учится";
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new(text, &morph);
        assert_eq!(run_detector(&r, &ctx(&analysis)).unwrap().len(), 1);
    }

    #[test]
    fn repeated_word_ignores_transcription_symbols_and_line_boundaries() {
        assert!(repeated_word_surface_is_actionable("дом"));
        assert!(!repeated_word_surface_is_actionable("t"));
        assert!(!repeated_word_surface_is_actionable("я"));

        let rule = rule(Detector::RepeatedWord {
            message: "x".into(),
        });
        let morph = MorphLexicon::empty();
        for text in ["t t’", "Ha Ha Tonka", "История\nИстория продолжается"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
        let analysis = AnalysisContext::new("История история продолжается", &morph);
        assert_eq!(run_detector(&rule, &ctx(&analysis)).unwrap().len(), 1);
    }

    #[test]
    fn terminal_punctuation_before_closing_delimiters_is_complete() {
        for text in [
            "Он спросил: «что делать дальше?»",
            r#"Он сказал: "Готово!""#,
            "Он уточнил (точно?).",
        ] {
            assert!(text_has_sentence_terminal(text), "{text}");
        }
        for text in ["Он сказал: «готово»", "Он уточнил (точно)"] {
            assert!(!text_has_sentence_terminal(text), "{text}");
        }
    }

    #[test]
    fn detects_basic_pol_compound_spacing() {
        let r = rule(Detector::PolCompoundHyphenMissing { message: "x".into() });
        let text = "пол яблока и пол чайной ложки";
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("пол-яблока"));
    }

    #[test]
    fn detects_basic_preposition_government() {
        let r = rule(Detector::PrepositionGovernmentBasic { message: "x".into() });
        let text = "к дом";
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("к дому"));
    }

    #[test]
    fn preposition_government_suppresses_name_uncertainty_and_fixed_role_forms() {
        let r = rule(Detector::PrepositionGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "магнус\tмагнус\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim|Name\n\
             финка\tфинка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\n\
             тан\tтан\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
             выселок\tвыселок\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             моника\tмоника\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim|Name\n\
             прачки\tпрачка\tNOUN\tgender=fem|number=plur|case=nom|animacy=anim\n\
             жёны\tжена\tNOUN\tgender=fem|number=plur|case=nom|animacy=anim\n\
             проект\tпроект\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        );

        for text in [
            "для Магнус",
            "для Финка",
            "У Тан",
            "от Выселок",
            "у моника",
            "в прачки",
            "в жёны",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }

        let true_error = AnalysisContext::new("для проект", &morph);
        assert_eq!(run_detector(&r, &ctx(&true_error)).unwrap().len(), 1);
    }

    #[test]
    fn detects_preposition_nominal_group_government_through_fact_store() {
        let r = rule(Detector::PrepositionNominalGroupGovernmentBasic { message: "x".into() });
        let text = "согласно новому приказа";
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind),
            Some(DiagnosticProofKind::GovernmentConflict)
        );
        assert_eq!(
            issues[0].replacement.as_deref(),
            Some("согласно новому приказу")
        );
        assert!(analysis.summary().fact_store_cached);
    }

    #[test]
    fn distributive_po_one_narrows_replacement_to_dative() {
        let rule = rule(Detector::PrepositionNominalGroupGovernmentBasic {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "одной\tодин\tADJF\tgender=fem|number=sing|case=dat|adj_form=full|Anum|Apro\tone\tone\n\
             одной\tодин\tADJF\tgender=fem|number=sing|case=prep|adj_form=full|Anum|Apro\tone\tone\n\
             команды\tкоманда\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\tteam\tteam\n\
             команде\tкоманда\tNOUN\tgender=fem|number=sing|case=dat|animacy=inan\tteam\tteam\n\
             команде\tкоманда\tNOUN\tgender=fem|number=sing|case=prep|animacy=inan\tteam\tteam\n\
             команду\tкоманда\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\tteam\tteam\n",
        );
        let analysis = AnalysisContext::new("по одной команды", &morph);
        let issues = run_detector(&rule, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("по одной команде"));
        assert_eq!(
            issues[0]
                .proof
                .as_ref()
                .and_then(|proof| proof.conflict.as_ref())
                .map(|conflict| conflict.expected.clone()),
            Some(vec!["Dative".into(), "Accusative".into(), "Prepositional".into()])
        );
    }

    #[test]
    fn ambiguous_po_case_without_distributive_one_has_no_replacement() {
        let rule = rule(Detector::PrepositionGovernmentBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "пытками\tпытка\tNOUN\tgender=fem|number=plur|case=ins|animacy=inan\ttorture\ttorture\n\
             пыткам\tпытка\tNOUN\tgender=fem|number=plur|case=dat|animacy=inan\ttorture\ttorture\n\
             пытки\tпытка\tNOUN\tgender=fem|number=plur|case=acc|animacy=inan\ttorture\ttorture\n\
             пытках\tпытка\tNOUN\tgender=fem|number=plur|case=prep|animacy=inan\ttorture\ttorture\n",
        );
        let analysis = AnalysisContext::new("по пытками", &morph);
        let issues = run_detector(&rule, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement, None);
    }

    #[test]
    fn adjective_noun_detector_prefers_lowercase_common_noun_over_surname_homonym() {
        let r = rule(Detector::AdjNounAgreementDemo { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "красивый\tкрасивый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\tlemma:beautiful\tparadigm:beautiful\n\
             красивая\tкрасивый\tADJ\tgender=fem|number=sing|case=nom|adj_form=full\tlemma:beautiful\tparadigm:beautiful\n\
             машина\tмашин\tNOUN\tgender=masc|number=sing|case=acc|Surn\tlemma:surname\tparadigm:surname\n\
             машина\tмашина\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\tlemma:car\tparadigm:car\n",
        );
        let analysis = AnalysisContext::new("красивый машина", &morph);

        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("красивая машина"));
    }

    #[test]
    fn oba_obe_gender_detector_is_typed_conservative_and_fixable() {
        let rule = rule(Detector::ObaObeGenderAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "оба\tоба\tNUMR\tgender=masc|case=nom\toba\toba\n\
             оба\tоба\tNUMR\tgender=neut|case=nom\toba\toba\n\
             оба\tоба\tNUMR\tgender=masc|case=acc|animacy=inan\toba\toba\n\
             оба\tоба\tNUMR\tgender=neut|case=acc|animacy=inan\toba\toba\n\
             обе\tоба\tNUMR\tgender=fem|case=nom\toba\toba\n\
             обе\tоба\tNUMR\tgender=fem|case=acc|animacy=inan\toba\toba\n\
             обоих\tоба\tNUMR\tgender=masc|case=gen\toba\toba\n\
             обоих\tоба\tNUMR\tgender=masc|case=acc|animacy=anim\toba\toba\n\
             обоих\tоба\tNUMR\tgender=masc|case=prep\toba\toba\n\
             обоих\tоба\tNUMR\tgender=neut|case=gen\toba\toba\n\
             обоих\tоба\tNUMR\tgender=neut|case=prep\toba\toba\n\
             обеих\tоба\tNUMR\tgender=fem|case=gen\toba\toba\n\
             обеих\tоба\tNUMR\tgender=fem|case=acc|animacy=anim\toba\toba\n\
             обеих\tоба\tNUMR\tgender=fem|case=prep\toba\toba\n\
             обоим\tоба\tNUMR\tgender=masc|case=dat\toba\toba\n\
             обоим\tоба\tNUMR\tgender=neut|case=dat\toba\toba\n\
             обеим\tоба\tNUMR\tgender=fem|case=dat\toba\toba\n\
             обоими\tоба\tNUMR\tgender=masc|case=ins\toba\toba\n\
             обоими\tоба\tNUMR\tgender=neut|case=ins\toba\toba\n\
             обеими\tоба\tNUMR\tgender=fem|case=ins\toba\toba\n\
             брата\tбрат\tNOUN\tgender=masc|number=sing|case=gen|animacy=anim\tbrother\tbrother\n\
             окна\tокно\tNOUN\tgender=neut|number=sing|case=gen|animacy=inan\twindow\twindow\n\
             сестры\tсестра\tNOUN\tgender=fem|number=sing|case=gen|animacy=anim\tsister\tsister\n\
             братьев\tбрат\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\tbrother\tbrother\n\
             сестёр\tсестра\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\tsister\tsister\n\
             коллеги\tколлега\tNOUN\tgender=common|number=sing|case=gen|animacy=anim\tcolleague\tcolleague\n\
             сестра\tсестра\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\tsister\tsister\n",
        );

        for text in [
            "оба брата",
            "оба окна",
            "обе сестры",
            "обоих братьев",
            "обеих сестёр",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }

        for (text, expected) in [
            ("оба сестры", "обе сестры"),
            ("обе брата", "оба брата"),
            ("обоих сестёр", "обеих сестёр"),
            ("обеих братьев", "обоих братьев"),
            ("Обоих сестёр", "Обеих сестёр"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
            assert_eq!(
                issues[0].proof.as_ref().map(|proof| proof.kind),
                Some(DiagnosticProofKind::AgreementConflict),
                "{text}"
            );
            assert!(issues[0].proof.as_ref().is_some_and(|proof| proof.is_actionable()));
        }

        for text in ["оба коллеги", "обоих, сестёр", "обе сестра"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn poltora_detector_checks_gender_count_and_pluralia_tantum() {
        let rule = rule(Detector::PoltoraAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "полтора\tполтора\tNUMR\tgender=masc|case=nom\tpoltora\tpoltora\n\
             полтора\tполтора\tNUMR\tgender=neut|case=nom\tpoltora\tpoltora\n\
             полтора\tполтора\tNUMR\tgender=masc|case=acc\tpoltora\tpoltora\n\
             полтора\tполтора\tNUMR\tgender=neut|case=acc\tpoltora\tpoltora\n\
             полторы\tполтора\tNUMR\tgender=fem|case=nom\tpoltora\tpoltora\n\
             полторы\tполтора\tNUMR\tgender=fem|case=acc\tpoltora\tpoltora\n\
             полутора\tполтора\tNUMR\tcase=gen\tpoltora\tpoltora\n\
             часу\tчас\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\thour\thour\n\
             часа\tчас\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\thour\thour\n\
             часов\tчас\tNOUN\tgender=masc|number=plur|case=gen|animacy=inan\thour\thour\n\
             часов\tчасы\tNOUN\tnumber=plur|case=gen|animacy=inan|Pltm\tclock\tclock\n\
             недели\tнеделя\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\tweek\tweek\n\
             недели\tнеделя\tNOUN\tgender=fem|number=plur|case=nom|animacy=inan\tweek\tweek\n\
             недели\tнеделя\tNOUN\tgender=fem|number=plur|case=acc|animacy=inan\tweek\tweek\n\
             недель\tнеделя\tNOUN\tgender=fem|number=plur|case=gen|animacy=inan\tweek\tweek\n\
             окна\tокно\tNOUN\tgender=neut|number=sing|case=gen|animacy=inan\twindow\twindow\n\
             суток\tсутки\tNOUN\tnumber=plur|case=gen|animacy=inan|Pltm\tday\tday\n",
        );

        for text in ["полтора часа", "полторы недели", "полтора окна"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }

        for (text, expected) in [
            ("полтора часов", "полтора часа"),
            ("полторы часа", "полтора часа"),
            ("полтора недели", "полторы недели"),
            ("полторы часов", "полтора часа"),
            ("полтора недель", "полторы недели"),
            ("Полторы часа", "Полтора часа"),
            ("полтора часу", "полтора часа"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
            assert_eq!(
                issues[0].proof.as_ref().map(|proof| proof.kind),
                Some(DiagnosticProofKind::QuantityConflict),
                "{text}"
            );
            assert!(issues[0].proof.as_ref().is_some_and(|proof| proof.is_actionable()));
        }

        for text in [
            "полтора суток",
            "полторы суток",
            "полутора часов",
            "полтора, часов",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn poltora_oblique_detector_requires_plural_and_preserves_case() {
        let rule = rule(Detector::PoltoraAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "полутора\tполтора\tNUMR\tcase=gen\tpoltora\tpoltora\n\
             полутора\tполтора\tNUMR\tcase=dat\tpoltora\tpoltora\n\
             полутора\tполтора\tNUMR\tcase=ins\tpoltora\tpoltora\n\
             полутора\tполтора\tNUMR\tcase=prep\tpoltora\tpoltora\n\
             часа\tчас\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\thour\thour\n\
             часов\tчас\tNOUN\tgender=masc|number=plur|case=gen|animacy=inan\thour\thour\n\
             часу\tчас\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\thour\thour\n\
             часу\tчас\tNOUN\tgender=masc|number=sing|case=gen2|animacy=inan\thour\thour\n\
             часу\tчас\tNOUN\tgender=masc|number=sing|case=loc2|animacy=inan\thour\thour\n\
             часам\tчас\tNOUN\tgender=masc|number=plur|case=dat|animacy=inan\thour\thour\n\
             часом\tчас\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\thour\thour\n\
             часами\tчас\tNOUN\tgender=masc|number=plur|case=ins|animacy=inan\thour\thour\n\
             часах\tчас\tNOUN\tgender=masc|number=plur|case=prep|animacy=inan\thour\thour\n\
             недели\tнеделя\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\tweek\tweek\n\
             недель\tнеделя\tNOUN\tgender=fem|number=plur|case=gen|animacy=inan\tweek\tweek\n\
             неделе\tнеделя\tNOUN\tgender=fem|number=sing|case=dat|animacy=inan\tweek\tweek\n\
             неделям\tнеделя\tNOUN\tgender=fem|number=plur|case=dat|animacy=inan\tweek\tweek\n\
             суток\tсутки\tNOUN\tnumber=plur|case=gen|animacy=inan|Pltm\tday\tday\n\
             суткам\tсутки\tNOUN\tnumber=plur|case=dat|animacy=inan|Pltm\tday\tday\n\
             сутки\tсутки\tNOUN\tnumber=plur|case=nom|animacy=inan|Pltm\tday\tday\n",
        );

        for text in [
            "полутора часов",
            "полутора часам",
            "полутора часами",
            "полутора часах",
            "полутора суток",
            "полутора суткам",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }

        for (text, expected) in [
            ("полутора часа", "полутора часов"),
            ("полутора часом", "полутора часами"),
            ("полутора недели", "полутора недель"),
            ("полутора неделе", "полутора неделям"),
            ("Полутора часа", "Полутора часов"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
            assert_eq!(
                issues[0].proof.as_ref().map(|proof| proof.kind),
                Some(DiagnosticProofKind::QuantityConflict),
                "{text}"
            );
        }

        let ambiguous = AnalysisContext::new("полутора часу", &morph);
        let issues = run_detector(&rule, &ctx(&ambiguous)).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement, None);
        assert!(issues[0].proof.as_ref().is_some_and(|proof| proof.is_actionable()));

        for text in ["полутора сутки", "полутора, часа"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn collective_numeral_detector_rejects_feminine_person_nouns_only() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "двое\tдвое\tNUMR\tcase=nom|Coll\ttwo-coll\ttwo-coll\n\
             двое\tдвое\tNUMR\tcase=acc|animacy=inan|Coll\ttwo-coll\ttwo-coll\n\
             трое\tтрое\tNUMR\tcase=nom|Coll\tthree-coll\tthree-coll\n\
             трое\tтрое\tNUMR\tcase=acc|animacy=inan|Coll\tthree-coll\tthree-coll\n\
             двоих\tдвое\tNUMR\tcase=gen|Coll\ttwo-coll\ttwo-coll\n\
             двоих\tдвое\tNUMR\tcase=acc|animacy=anim|Coll\ttwo-coll\ttwo-coll\n\
             двоих\tдвое\tNUMR\tcase=prep|Coll\ttwo-coll\ttwo-coll\n\
             две\tдва\tNUMR\tgender=fem|case=nom\ttwo-card\ttwo-card\n\
             две\tдва\tNUMR\tgender=fem|case=acc|animacy=inan\ttwo-card\ttwo-card\n\
             три\tтри\tNUMR\tcase=nom\tthree-card\tthree-card\n\
             три\tтри\tNUMR\tcase=acc|animacy=inan\tthree-card\tthree-card\n\
             девушек\tдевушка\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\tgirl\tgirl\n\
             девушек\tдевушка\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\tgirl\tgirl\n\
             девушки\tдевушка\tNOUN\tgender=fem|number=sing|case=gen|animacy=anim\tgirl\tgirl\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\twoman\twoman\n\
             женщины\tженщина\tNOUN\tgender=fem|number=sing|case=gen|animacy=anim\twoman\twoman\n\
             мужчин\tмужчина\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\tman\tman\n\
             мужчин\tмужчина\tNOUN\tgender=masc|number=plur|case=acc|animacy=anim\tman\tman\n\
             детей\tребёнок\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\tchild\tchild\n\
             детей\tребёнок\tNOUN\tgender=masc|number=plur|case=acc|animacy=anim\tchild\tchild\n\
             суток\tсутки\tNOUN\tnumber=plur|case=gen|animacy=inan|Pltm\tday\tday\n\
             коллег\tколлега\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim|Ms-f\tcolleague\tcolleague\n\
             девушка\tдевушка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\tgirl\tgirl\n",
        );

        for text in ["двое мужчин", "трое детей", "двое суток", "двое коллег"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }

        for (text, expected) in [
            ("двое девушек", "две девушки"),
            ("трое женщин", "три женщины"),
            ("Двое девушек", "Две девушки"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
            assert_eq!(
                issues[0].proof.as_ref().map(|proof| proof.kind),
                Some(DiagnosticProofKind::QuantityConflict),
                "{text}"
            );
            assert!(issues[0].proof.as_ref().is_some_and(|proof| proof.is_actionable()));
        }

        for text in ["двое, девушек", "двое девушка"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn oblique_collective_numerals_preserve_case_for_feminine_person_nouns() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "двоих\tдвое\tNUMR\tcase=gen|Coll\ttwo-coll\ttwo-coll\n\
             двоих\tдвое\tNUMR\tcase=acc|animacy=anim|Coll\ttwo-coll\ttwo-coll\n\
             двоих\tдвое\tNUMR\tcase=prep|Coll\ttwo-coll\ttwo-coll\n\
             троих\tтрое\tNUMR\tcase=gen|Coll\tthree-coll\tthree-coll\n\
             троих\tтрое\tNUMR\tcase=acc|animacy=anim|Coll\tthree-coll\tthree-coll\n\
             троих\tтрое\tNUMR\tcase=prep|Coll\tthree-coll\tthree-coll\n\
             двоими\tдвое\tNUMR\tcase=ins|Coll\ttwo-coll\ttwo-coll\n\
             троими\tтрое\tNUMR\tcase=ins|Coll\tthree-coll\tthree-coll\n\
             двоим\tдвое\tNUMR\tcase=dat|Coll\ttwo-coll\ttwo-coll\n\
             девушек\tдевушка\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\tgirl\tgirl\n\
             девушек\tдевушка\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\tgirl\tgirl\n\
             девушках\tдевушка\tNOUN\tgender=fem|number=plur|case=prep|animacy=anim\tgirl\tgirl\n\
             девушками\tдевушка\tNOUN\tgender=fem|number=plur|case=ins|animacy=anim\tgirl\tgirl\n\
             девушкам\tдевушка\tNOUN\tgender=fem|number=plur|case=dat|animacy=anim\tgirl\tgirl\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\twoman\twoman\n\
             женщинами\tженщина\tNOUN\tgender=fem|number=plur|case=ins|animacy=anim\twoman\twoman\n\
             мужчин\tмужчина\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\tman\tman\n\
             коллег\tколлега\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim|Ms-f\tcolleague\tcolleague\n",
        );

        for text in ["двоих мужчин", "двоих коллег"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }

        for (text, expected) in [
            ("двоих девушек", "двух девушек"),
            ("троих женщин", "трёх женщин"),
            ("двоих девушках", "двух девушках"),
            ("двоими девушками", "двумя девушками"),
            ("троими женщинами", "тремя женщинами"),
            ("Двоих девушек", "Двух девушек"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
            assert_eq!(
                issues[0].proof.as_ref().map(|proof| proof.kind),
                Some(DiagnosticProofKind::QuantityConflict),
                "{text}"
            );
        }

        for text in ["двоим девушкам", "двоих, девушек"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn dative_collective_homonyms_require_unique_preposition_government() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "двоим\tдвое\tNUMR\tcase=dat|Coll\ttwo-coll\ttwo-coll\n\
             двоим\tдвоить\tVERB\tnumber=plur|person=1|tense=pres|verb_form=finite\n\
             троим\tтрое\tNUMR\tcase=dat|Coll\tthree-coll\tthree-coll\n\
             троим\tтроить\tVERB\tnumber=plur|person=1|tense=pres|verb_form=finite\n\
             девушкам\tдевушка\tNOUN\tgender=fem|number=plur|case=dat|animacy=anim\tgirl\tgirl\n\
             девушек\tдевушка\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\tgirl\tgirl\n\
             женщинам\tженщина\tNOUN\tgender=fem|number=plur|case=dat|animacy=anim\twoman\twoman\n\
             мужчинам\tмужчина\tNOUN\tgender=masc|number=plur|case=dat|animacy=anim\tman\tman\n\
             коллегам\tколлега\tNOUN\tgender=fem|number=plur|case=dat|animacy=anim|Ms-f\tcolleague\tcolleague\n\
             саням\tсани\tNOUN\tnumber=plur|case=dat|animacy=inan|Pltm\tsled\tsled\n",
        );

        for (text, expected) in [
            ("к двоим девушкам", "двум девушкам"),
            ("благодаря троим женщинам", "трём женщинам"),
            ("Согласно Двоим девушкам", "Двум девушкам"),
            ("вопреки троим женщинам", "трём женщинам"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
            let proof = issues[0].proof.as_ref().expect("proof");
            assert_eq!(proof.kind, DiagnosticProofKind::QuantityConflict);
            assert!(proof.facts.iter().any(|fact| fact.key == "preposition"));
            assert!(proof
                .facts
                .iter()
                .any(|fact| fact.key == "resolved_case" && fact.value == "dative"));
        }

        for text in [
            "двоим девушкам",
            "о двоим девушкам",
            "к двоим мужчинам",
            "к двоим коллегам",
            "к двоим саням",
            "к двоим, девушкам",
            "к двоим девушек",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn collective_range_uses_paucal_and_many_cardinal_targets() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "четверо\tчетверо\tNUMR\tcase=nom|Coll\tfour-coll\tfour-coll\n\
             четверо\tчетверо\tNUMR\tcase=acc|animacy=inan|Coll\tfour-coll\tfour-coll\n\
             пятеро\tпятеро\tNUMR\tcase=nom|Coll\tfive-coll\tfive-coll\n\
             пятеро\tпятеро\tNUMR\tcase=acc|animacy=inan|Coll\tfive-coll\tfive-coll\n\
             шестеро\tшестеро\tNUMR\tcase=nom|Coll\tsix-coll\tsix-coll\n\
             шестеро\tшестеро\tNUMR\tcase=acc|animacy=inan|Coll\tsix-coll\tsix-coll\n\
             семеро\tсемеро\tNUMR\tcase=nom|Coll\tseven-coll\tseven-coll\n\
             семеро\tсемеро\tNUMR\tcase=acc|animacy=inan|Coll\tseven-coll\tseven-coll\n\
             восьмеро\tвосьмеро\tNUMR\tcase=nom|Coll\teight-coll\teight-coll\n\
             восьмеро\tвосьмеро\tNUMR\tcase=acc|animacy=inan|Coll\teight-coll\teight-coll\n\
             девятеро\tдевятеро\tNUMR\tcase=nom|Coll\tnine-coll\tnine-coll\n\
             девятеро\tдевятеро\tNUMR\tcase=acc|animacy=inan|Coll\tnine-coll\tnine-coll\n\
             десятеро\tдесятеро\tNUMR\tcase=nom|Coll\tten-coll\tten-coll\n\
             десятеро\tдесятеро\tNUMR\tcase=acc|animacy=inan|Coll\tten-coll\tten-coll\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\twoman\twoman\n\
             женщины\tженщина\tNOUN\tgender=fem|number=sing|case=gen|animacy=anim\twoman\twoman\n\
             девушек\tдевушка\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\tgirl\tgirl\n\
             девушек\tдевушка\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\tgirl\tgirl\n\
             девушки\tдевушка\tNOUN\tgender=fem|number=sing|case=gen|animacy=anim\tgirl\tgirl\n\
             девочек\tдевочка\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\tlittle-girl\tlittle-girl\n\
             девочек\tдевочка\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\tlittle-girl\tlittle-girl\n\
             девочки\tдевочка\tNOUN\tgender=fem|number=sing|case=gen|animacy=anim\tlittle-girl\tlittle-girl\n\
             мужчин\tмужчина\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\tman\tman\n\
             детей\tребёнок\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\tchild\tchild\n\
             суток\tсутки\tNOUN\tnumber=plur|case=gen|animacy=inan|Pltm\tday\tday\n\
             коллег\tколлега\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim|Ms-f\tcolleague\tcolleague\n",
        );

        for text in [
            "четверо мужчин",
            "пятеро детей",
            "шестеро суток",
            "семеро коллег",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }

        for (text, expected) in [
            ("четверо женщин", "четыре женщины"),
            ("пятеро девушек", "пять девушек"),
            ("шестеро девочек", "шесть девочек"),
            ("семеро женщин", "семь женщин"),
            ("восьмеро девушек", "восемь девушек"),
            ("девятеро женщин", "девять женщин"),
            ("десятеро девушек", "десять девушек"),
            ("Четверо женщин", "Четыре женщины"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
            assert_eq!(
                issues[0].proof.as_ref().map(|proof| proof.kind),
                Some(DiagnosticProofKind::QuantityConflict),
                "{text}"
            );
        }

        let punctuation = AnalysisContext::new("четверо, женщин", &morph);
        assert!(run_detector(&rule, &ctx(&punctuation)).unwrap().is_empty());
    }

    #[test]
    fn safe_oblique_collective_range_avoids_erykh_case_guessing() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "четверых\tчетверо\tNUMR\tcase=gen|Coll\tfour\tfour\n\
             четверых\tчетверо\tNUMR\tcase=acc|animacy=anim|Coll\tfour\tfour\n\
             четверых\tчетверо\tNUMR\tcase=prep|Coll\tfour\tfour\n\
             четверым\tчетверо\tNUMR\tcase=dat|Coll\tfour\tfour\n\
             четверыми\tчетверо\tNUMR\tcase=ins|Coll\tfour\tfour\n\
             пятерых\tпятеро\tNUMR\tcase=gen|Coll\tfive\tfive\n\
             пятерых\tпятеро\tNUMR\tcase=acc|animacy=anim|Coll\tfive\tfive\n\
             пятерых\tпятеро\tNUMR\tcase=prep|Coll\tfive\tfive\n\
             пятерым\tпятеро\tNUMR\tcase=dat|Coll\tfive\tfive\n\
             пятерыми\tпятеро\tNUMR\tcase=ins|Coll\tfive\tfive\n\
             шестерым\tшестеро\tNUMR\tcase=dat|Coll\tsix\tsix\n\
             шестерыми\tшестеро\tNUMR\tcase=ins|Coll\tsix\tsix\n\
             семерым\tсемеро\tNUMR\tcase=dat|Coll\tseven\tseven\n\
             семерыми\tсемеро\tNUMR\tcase=ins|Coll\tseven\tseven\n\
             восьмерым\tвосьмеро\tNUMR\tcase=dat|Coll\teight\teight\n\
             восьмерыми\tвосьмеро\tNUMR\tcase=ins|Coll\teight\teight\n\
             девятерым\tдевятеро\tNUMR\tcase=dat|Coll\tnine\tnine\n\
             девятерыми\tдевятеро\tNUMR\tcase=ins|Coll\tnine\tnine\n\
             десятерым\tдесятеро\tNUMR\tcase=dat|Coll\tten\tten\n\
             десятерыми\tдесятеро\tNUMR\tcase=ins|Coll\tten\tten\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\twoman\twoman\n\
             женщинах\tженщина\tNOUN\tgender=fem|number=plur|case=prep|animacy=anim\twoman\twoman\n\
             женщинам\tженщина\tNOUN\tgender=fem|number=plur|case=dat|animacy=anim\twoman\twoman\n\
             женщинами\tженщина\tNOUN\tgender=fem|number=plur|case=ins|animacy=anim\twoman\twoman\n\
             мужчинам\tмужчина\tNOUN\tgender=masc|number=plur|case=dat|animacy=anim\tman\tman\n",
        );

        for (text, expected) in [
            ("четверых женщин", "четырёх женщин"),
            ("четверым женщинам", "четырём женщинам"),
            ("четверыми женщинами", "четырьмя женщинами"),
            ("пятерым женщинам", "пяти женщинам"),
            ("пятерыми женщинами", "пятью женщинами"),
            ("шестерым женщинам", "шести женщинам"),
            ("шестерыми женщинами", "шестью женщинами"),
            ("семерым женщинам", "семи женщинам"),
            ("семерыми женщинами", "семью женщинами"),
            ("восьмерым женщинам", "восьми женщинам"),
            ("восьмерыми женщинами", "восемью женщинами"),
            ("девятерым женщинам", "девяти женщинам"),
            ("девятерыми женщинами", "девятью женщинами"),
            ("десятерым женщинам", "десяти женщинам"),
            ("десятерыми женщинами", "десятью женщинами"),
            ("Четверых женщин", "Четырёх женщин"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
        }

        for text in ["пятерых женщин", "четверым мужчинам"] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn erykh_collective_requires_preposition_proven_non_accusative_case() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "пятерых\tпятеро\tNUMR\tcase=gen|Coll\tfive\tfive\n\
             пятерых\tпятеро\tNUMR\tcase=acc|animacy=anim|Coll\tfive\tfive\n\
             пятерых\tпятеро\tNUMR\tcase=prep|Coll\tfive\tfive\n\
             шестерых\tшестеро\tNUMR\tcase=gen|Coll\tsix\tsix\n\
             шестерых\tшестеро\tNUMR\tcase=acc|animacy=anim|Coll\tsix\tsix\n\
             шестерых\tшестеро\tNUMR\tcase=prep|Coll\tsix\tsix\n\
             семерых\tсемеро\tNUMR\tcase=gen|Coll\tseven\tseven\n\
             семерых\tсемеро\tNUMR\tcase=acc|animacy=anim|Coll\tseven\tseven\n\
             семерых\tсемеро\tNUMR\tcase=prep|Coll\tseven\tseven\n\
             восьмерых\tвосьмеро\tNUMR\tcase=gen|Coll\teight\teight\n\
             восьмерых\tвосьмеро\tNUMR\tcase=acc|animacy=anim|Coll\teight\teight\n\
             восьмерых\tвосьмеро\tNUMR\tcase=prep|Coll\teight\teight\n\
             девятерых\tдевятеро\tNUMR\tcase=gen|Coll\tnine\tnine\n\
             девятерых\tдевятеро\tNUMR\tcase=acc|animacy=anim|Coll\tnine\tnine\n\
             девятерых\tдевятеро\tNUMR\tcase=prep|Coll\tnine\tnine\n\
             десятерых\tдесятеро\tNUMR\tcase=gen|Coll\tten\tten\n\
             десятерых\tдесятеро\tNUMR\tcase=acc|animacy=anim|Coll\tten\tten\n\
             десятерых\tдесятеро\tNUMR\tcase=prep|Coll\tten\tten\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\twoman\twoman\n\
             женщинах\tженщина\tNOUN\tgender=fem|number=plur|case=prep|animacy=anim\twoman\twoman\n\
             мужчин\tмужчина\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\tman\tman\n",
        );

        for (text, expected) in [
            ("для пятерых женщин", "пяти женщин"),
            ("о шестерых женщинах", "шести женщинах"),
            ("после семерых женщин", "семи женщин"),
            ("при восьмерых женщинах", "восьми женщинах"),
            ("около девятерых женщин", "девяти женщин"),
            ("без десятерых женщин", "десяти женщин"),
            ("Для Пятерых женщин", "Пяти женщин"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
            let proof = issues[0].proof.as_ref().expect("proof");
            assert_eq!(proof.kind, DiagnosticProofKind::QuantityConflict);
            assert!(proof.facts.iter().any(|fact| fact.key == "preposition"));
        }

        for text in [
            "пятерых женщин",
            "на пятерых женщин",
            "с пятерых женщин",
            "для пятерых мужчин",
            "для пятерых, женщин",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn erykh_collective_uses_proven_accusative_verb_frame() {
        let rule = rule(Detector::CollectiveFeminineNounBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "проверил\tпроверить\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|aspect=perf|tran\n\
             помог\tпомочь\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|aspect=perf\n\
             ждал\tждать\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|aspect=impf|tran\n\
             пятерых\tпятеро\tNUMR\tcase=gen|Coll\tfive\tfive\n\
             пятерых\tпятеро\tNUMR\tcase=acc|animacy=anim|Coll\tfive\tfive\n\
             пятерых\tпятеро\tNUMR\tcase=prep|Coll\tfive\tfive\n\
             шестерых\tшестеро\tNUMR\tcase=gen|Coll\tsix\tsix\n\
             шестерых\tшестеро\tNUMR\tcase=acc|animacy=anim|Coll\tsix\tsix\n\
             шестерых\tшестеро\tNUMR\tcase=prep|Coll\tsix\tsix\n\
             семерых\tсемеро\tNUMR\tcase=gen|Coll\tseven\tseven\n\
             семерых\tсемеро\tNUMR\tcase=acc|animacy=anim|Coll\tseven\tseven\n\
             семерых\tсемеро\tNUMR\tcase=prep|Coll\tseven\tseven\n\
             восьмерых\tвосьмеро\tNUMR\tcase=gen|Coll\teight\teight\n\
             восьмерых\tвосьмеро\tNUMR\tcase=acc|animacy=anim|Coll\teight\teight\n\
             восьмерых\tвосьмеро\tNUMR\tcase=prep|Coll\teight\teight\n\
             девятерых\tдевятеро\tNUMR\tcase=gen|Coll\tnine\tnine\n\
             девятерых\tдевятеро\tNUMR\tcase=acc|animacy=anim|Coll\tnine\tnine\n\
             девятерых\tдевятеро\tNUMR\tcase=prep|Coll\tnine\tnine\n\
             десятерых\tдесятеро\tNUMR\tcase=gen|Coll\tten\tten\n\
             десятерых\tдесятеро\tNUMR\tcase=acc|animacy=anim|Coll\tten\tten\n\
             десятерых\tдесятеро\tNUMR\tcase=prep|Coll\tten\tten\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim\twoman\twoman\n\
             женщин\tженщина\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim\twoman\twoman\n\
             женщинами\tженщина\tNOUN\tgender=fem|number=plur|case=ins|animacy=anim\twoman\twoman\n\
             мужчин\tмужчина\tNOUN\tgender=masc|number=plur|case=gen|animacy=anim\tman\tman\n\
             мужчин\tмужчина\tNOUN\tgender=masc|number=plur|case=acc|animacy=anim\tman\tman\n\
             коллег\tколлега\tNOUN\tgender=fem|number=plur|case=gen|animacy=anim|Ms-f\tcolleague\tcolleague\n\
             коллег\tколлега\tNOUN\tgender=fem|number=plur|case=acc|animacy=anim|Ms-f\tcolleague\tcolleague\n",
        );

        for (text, expected) in [
            ("проверил пятерых женщин", "пять женщин"),
            ("проверил шестерых женщин", "шесть женщин"),
            ("проверил семерых женщин", "семь женщин"),
            ("проверил восьмерых женщин", "восемь женщин"),
            ("проверил девятерых женщин", "девять женщин"),
            ("проверил десятерых женщин", "десять женщин"),
            ("Проверил Пятерых женщин", "Пять женщин"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&rule, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
            let proof = issues[0].proof.as_ref().expect("proof");
            assert_eq!(proof.kind, DiagnosticProofKind::QuantityConflict);
            assert!(proof.facts.iter().any(|fact| {
                fact.key == "verb_governor" && lower_ru(&fact.value) == "проверил"
            }));
            assert!(proof
                .facts
                .iter()
                .any(|fact| fact.key == "resolved_case" && fact.value == "accusative"));
        }

        for text in [
            "пятерых женщин",
            "проверил пятерых мужчин",
            "проверил пятерых коллег",
            "помог пятерых женщин",
            "ждал пятерых женщин",
            "проверил пятерых женщинами",
            "проверил пятерых, женщин",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            assert!(run_detector(&rule, &ctx(&analysis)).unwrap().is_empty(), "{text}");
        }
    }

    #[test]
    fn typed_compound_numeral_accepts_known_components_with_noun_homonyms() {
        let r = rule(Detector::TypedCompoundNumeralNominalGroupAgreementBasic {
            message: "x".into(),
        });
        let morph = MorphLexicon::parse_tsv(
            "сто\tсто\tNUMR\tcase=nom\n\
             сто\tсто\tNOUN\tgender=fem|number=sing|case=nom\n\
             двадцать\tдвадцать\tNUMR\tcase=nom\n\
             два\tдва\tNUMR\tcase=nom|gender=masc\n\
             пять\tпять\tNUMR\tcase=nom\n\
             новых\tновый\tADJ\tnumber=plur|case=gen\n\
             новых\tновое\tNOUN\tnumber=plur|case=gen\n\
             дом\tдом\tNOUN\tgender=masc|number=sing|case=nom\n\
             дома\tдом\tNOUN\tgender=masc|number=sing|case=gen\n\
             дома\tдом\tNOUN\tgender=masc|number=plur|case=nom\n",
        );

        for text in [
            "Сто двадцать два новых дом",
            "Сто двадцать пять дома",
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();
            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(
                issues[0].proof.as_ref().map(|proof| proof.kind),
                Some(DiagnosticProofKind::QuantityConflict),
                "{text}"
            );
        }
    }

    #[test]
    fn numeral_noun_detector_suggests_case_and_number_replacement() {
        let r = rule(Detector::NumeralNounAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::demo();

        let paucal = AnalysisContext::new("два дом", &morph);
        let paucal_issues = run_detector(&r, &ctx(&paucal)).unwrap();
        assert_eq!(paucal_issues.len(), 1);
        assert_eq!(paucal_issues[0].replacement.as_deref(), Some("два дома"));

        let many = AnalysisContext::new("пять дом", &morph);
        let many_issues = run_detector(&r, &ctx(&many)).unwrap();
        assert_eq!(many_issues.len(), 1);
        assert_eq!(many_issues[0].replacement.as_deref(), Some("пять домов"));
    }

    #[test]
    fn adjacent_quantity_rule_ignores_ambiguous_modifier_before_noun() {
        let r = rule(Detector::NumeralNounAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "два\tдва\tNUMR\tcase=nom\n\
             новых\tновый\tADJ\tnumber=plur|case=gen\n\
             новых\tновое\tNOUN\tnumber=plur|case=gen\n\
             дом\tдом\tNOUN\tgender=masc|number=sing|case=nom\n\
             дома\tдом\tNOUN\tgender=masc|number=sing|case=gen\n",
        );
        let analysis = AnalysisContext::new("два новых дом", &morph);

        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert!(issues.is_empty());
    }

    #[test]
    fn detects_verb_government_through_fact_store() {
        let r = rule(Detector::VerbGovernmentBasic { message: "x".into() });
        let text = "ждать ответу";
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind),
            Some(DiagnosticProofKind::GovernmentConflict)
        );
        assert!(analysis.summary().fact_store_cached);
    }

    #[test]
    fn agreement_detector_emits_diagnostic_proof() {
        let r = rule(Detector::NominalGroupModifierAgreementBasic { message: "x".into() });
        let text = "красивый машина";
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert!(!issues.is_empty());
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind),
            Some(DiagnosticProofKind::AgreementConflict)
        );
    }

    #[test]
    fn modifier_head_detector_suggests_verified_modifier_replacement() {
        let r = rule(Detector::NominalGroupModifierAgreementBasic { message: "x".into() });
        let text = "Новый приказу";
        let morph = MorphLexicon::demo();
        let observed = morph.analyze("Новый").pop().expect("observed modifier");
        let target = ExpectedModifierForm {
            case: crate::morph::Case::Dative,
            number: crate::morph::Number::Singular,
            gender: Some(crate::morph::Gender::Masculine),
        };
        assert!(morph
            .analyses_for_lemma("новый")
            .iter()
            .any(|candidate| analysis_matches_modifier_target(candidate, &observed, target)));
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Новому приказу"));
    }

    #[test]
    fn modifier_replacement_preserves_positive_degree_in_linked_paradigm() {
        let r = rule(Detector::NominalGroupModifierAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "новый\tновый\tADJF\tADJF|Qual|masc|sing|nomn\tlemma:new\tparadigm:new\n\
             новому\tновый\tADJF\tADJF|Qual|masc|sing|datv\tlemma:new\tparadigm:new\n\
             новейшему\tновый\tADJF\tADJF|Qual|Supr|masc|sing|datv\tlemma:new\tparadigm:new\n\
             наиновейшему\tновый\tADJF\tADJF|Qual|Supr|masc|sing|datv\tlemma:new\tparadigm:new\n\
             приказу\tприказ\tNOUN\tNOUN|masc|sing|datv|inan\tlemma:order\tparadigm:order\n",
        );
        let analysis = AnalysisContext::new("Новый приказу", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Новому приказу"));
    }

    #[test]
    fn subject_predicate_detector_suggests_verified_past_tense_replacement() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let text = "Девочка пришёл";
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind),
            Some(DiagnosticProofKind::AgreementConflict)
        );
        assert_eq!(issues[0].replacement.as_deref(), Some("Девочка пришла"));
    }


    #[test]
    fn subject_predicate_replacement_uses_irregular_dictionary_paradigm() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom\tlemma:girl\tparadigm:girl\n\
             дети\tребёнок\tNOUN\tnumber=plur|case=nom\tlemma:children\tparadigm:children\n\
             нёс\tнесу\tVERB\tgender=masc|number=sing|tense=past|aspect=impf\tlemma:carry\tparadigm:carry\n\
             несла\tнесу\tVERB\tgender=fem|number=sing|tense=past|aspect=impf\tlemma:carry\tparadigm:carry\n\
             несли\tнесу\tVERB\tnumber=plur|tense=past|aspect=impf\tlemma:carry\tparadigm:carry\n",
        );

        for (text, expected) in [
            ("Девочка нёс", "Девочка несла"),
            ("Дети нёс", "Дети несли"),
        ] {
            let analysis = AnalysisContext::new(text, &morph);
            let issues = run_detector(&r, &ctx(&analysis)).unwrap();

            assert_eq!(issues.len(), 1, "{text}");
            assert_eq!(issues[0].replacement.as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn subject_predicate_replacement_uses_person_number_paradigm() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "мы\tмы\tNPRO\tnumber=plur|person=1|case=nom\tlemma:we\tparadigm:we\n\
             будет\tбыть\tVERB\tnumber=sing|person=3|tense=futr|mood=indc\tlemma:be\tparadigm:be\n\
             будем\tбыть\tVERB\tnumber=plur|person=1|tense=futr|mood=indc\tlemma:be\tparadigm:be\n",
        );
        let analysis = AnalysisContext::new("Мы будет", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("Мы будем"));
    }

    #[test]
    fn subject_predicate_replacement_stays_silent_for_ambiguous_paradigms() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom\tlemma:girl\tparadigm:girl\n\
             делал\tделать\tVERB\tgender=masc|number=sing|tense=past\tlemma:do\tparadigm:do\n\
             делала\tделать\tVERB\tgender=fem|number=sing|tense=past\tlemma:do\tparadigm:do\n\
             делал\tделывать\tVERB\tgender=masc|number=sing|tense=past\tlemma:do-often\tparadigm:do-often\n\
             делывала\tделывать\tVERB\tgender=fem|number=sing|tense=past\tlemma:do-often\tparadigm:do-often\n",
        );
        let analysis = AnalysisContext::new("Девочка делал", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement, None);
    }

    #[test]
    fn subject_predicate_detector_allows_feminine_agreement_for_role_nouns_only() {
        let r = rule(Detector::SubjectPredicateAgreementBasic { message: "x".into() });
        let morph = MorphLexicon::parse_tsv(
            "врач\tврач\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\tlemma:doctor\tparadigm:doctor\n\
             мальчик\tмальчик\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\tlemma:boy\tparadigm:boy\n\
             убийца\tубийца\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim|Ms-f\tlemma:killer\tparadigm:killer\n\
             коллега\tколлега\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim|Ms-f\tlemma:colleague\tparadigm:colleague\n\
             госсекретарь\tгоссекретарь\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\tlemma:secretary\tparadigm:secretary\n\
             девочка\tдевочка\tNOUN\tgender=fem|number=sing|case=nom|animacy=anim\tlemma:girl\tparadigm:girl\n\
             пришла\tприйти\tVERB\tgender=fem|number=sing|tense=past\tlemma:come\tparadigm:come\n\
             пришёл\tприйти\tVERB\tgender=masc|number=sing|tense=past\tlemma:come\tparadigm:come\n\
             пришли\tприйти\tVERB\tnumber=plur|tense=past\tlemma:come\tparadigm:come\n",
        );

        let valid = AnalysisContext::new("Врач пришла", &morph);
        assert!(run_detector(&r, &ctx(&valid)).unwrap().is_empty());

        for text in [
            "Убийца пришёл",
            "Коллега пришёл",
            "Госсекретарь пришла",
        ] {
            let semantic_gender = AnalysisContext::new(text, &morph);
            assert!(run_detector(&r, &ctx(&semantic_gender)).unwrap().is_empty(), "{text}");
        }

        let lexical_gender = AnalysisContext::new("Мальчик пришла", &morph);
        assert_eq!(run_detector(&r, &ctx(&lexical_gender)).unwrap().len(), 1);
        let feminine_lexical_gender = AnalysisContext::new("Девочка пришёл", &morph);
        assert_eq!(
            run_detector(&r, &ctx(&feminine_lexical_gender)).unwrap().len(),
            1
        );

        let number_conflict = AnalysisContext::new("Врач пришли", &morph);
        assert_eq!(run_detector(&r, &ctx(&number_conflict)).unwrap().len(), 1);
    }

    #[test]
    fn coordination_comma_detector_uses_punctuation_slots() {
        let r = rule(Detector::CoordinationCommaBasic { message: "x".into() });
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("быстрый точный анализатор", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind),
            Some(DiagnosticProofKind::BoundarySuppression)
        );
        assert!(analysis.summary().fact_store_cached);
    }

    #[test]
    fn document_abbreviation_detector_uses_document_context() {
        let r = rule(Detector::DocumentAbbreviationExpansion { message: "x".into() });
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("ООН обновила доклад. ООН опубликовала приложение.", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind),
            Some(DiagnosticProofKind::DocumentAbbreviation)
        );
    }

    #[test]
    fn document_style_detector_uses_document_context() {
        let r = rule(Detector::DocumentStyleConsistency { message: "x".into() });
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("# План\n- первый пункт\n* второй пункт", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind),
            Some(DiagnosticProofKind::DocumentConsistency)
        );
    }

    #[test]
    fn detects_clitic_hyphen_missing_from_model() {
        let r = rule(Detector::CliticHyphenMissing {
            group: "emphatic_to_pronoun_seed".into(),
            message: "x".into(),
        });
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("он то понял", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("он-то"));
    }

    #[test]
    fn detects_negated_verbal_form_spacing() {
        let r = rule(Detector::NegatedVerbSpacingBasic { message: "x".into() });
        let morph = MorphLexicon::demo();
        let analysis = AnalysisContext::new("он нехочет спорить", &morph);
        let issues = run_detector(&r, &ctx(&analysis)).unwrap();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].replacement.as_deref(), Some("не хочет"));
    }

}
