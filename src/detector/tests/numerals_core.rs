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
                issues[0].proof.as_ref().map(|proof| proof.kind()),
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
                issues[0].proof.as_ref().map(|proof| proof.kind()),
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
                issues[0].proof.as_ref().map(|proof| proof.kind()),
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
