fn expanded_agreement_lexicon() -> MorphLexicon {
    MorphLexicon::parse_tsv(
        "новый\tновый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full|degree=pos\n\
         новая\tновый\tADJ\tgender=fem|number=sing|case=nom|adj_form=full|degree=pos\n\
         новые\tновый\tADJ\tnumber=plur|case=nom|adj_form=full|degree=pos\n\
         важная\tважный\tADJ\tgender=fem|number=sing|case=nom|adj_form=full|degree=pos\n\
         важным\tважный\tADJ\tnumber=plur|case=dat|adj_form=full|degree=pos\n\
         служебный\tслужебный\tADJ\tgender=masc|number=sing|case=nom|adj_form=full|degree=pos\n\
         служебные\tслужебный\tADJ\tnumber=plur|case=nom|adj_form=full|degree=pos\n\
         новым\tновый\tADJ\tnumber=plur|case=dat|adj_form=full|degree=pos\n\
         локальный\tлокальный\tADJ\tgender=masc|number=sing|case=nom|adj_form=full|degree=pos\n\
         локальная\tлокальный\tADJ\tgender=fem|number=sing|case=nom|adj_form=full|degree=pos\n\
         локальные\tлокальный\tADJ\tnumber=plur|case=nom|adj_form=full|degree=pos\n\
         локальным\tлокальный\tADJ\tnumber=plur|case=dat|adj_form=full|degree=pos\n\
         схема\tсхема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\tproject:test:scheme\tproject:test:scheme\tproject.technical_test\n\
         схемам\tсхема\tNOUN\tgender=fem|number=plur|case=dat|animacy=inan\tproject:test:scheme\tproject:test:scheme\tproject.technical_test\n\
         токены\tтокен\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\tproject:test:token\tproject:test:token\tproject.technical_test\n\
         пальто\tпальто\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan|Fixd\n\
         саша\tсаша\tNOUN\tgender=common|number=sing|case=nom|animacy=anim|Name\n\
         субд\tсубд\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan|Abbr\n\
         загруженный\tзагрузить\tPRTF\tgender=masc|number=sing|case=nom|adj_form=full|degree=pos|prtf\n\
         больной\tбольной\tADJ\tgender=masc|number=sing|case=nom|adj_form=full|degree=pos\n\
         больной\tбольной\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
         печь\tпечь\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
         печь\tпечь\tVERB\tverb_form=infn\n",
    )
}

fn expanded_rule() -> Rule {
    rule(Detector::NominalModifierAgreementExpanded { message: "x".into() })
}

#[test]
fn expanded_multiple_modifiers_check_gender_number_and_case() {
    let morph = expanded_agreement_lexicon();
    for (text, expected_replacement) in [
        (
            "новый важная локальная схема",
            Some("новая важная локальная схема"),
        ),
        (
            "служебный новые локальные токены",
            Some("служебные новые локальные токены"),
        ),
        (
            "к новый важным локальным схемам",
            Some("новым важным локальным схемам"),
        ),
    ] {
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&expanded_rule(), &ctx(&analysis)).unwrap();
        assert_eq!(issues.len(), 1, "{text}: {issues:?}");
        assert_eq!(issues[0].replacement.as_deref(), expected_replacement, "{text}");
        assert_eq!(
            issues[0].proof.as_ref().map(|proof| proof.kind()),
            Some(DiagnosticProofKind::AgreementConflict),
            "{text}"
        );
    }
}

#[test]
fn expanded_multiple_conflicts_are_diagnostic_only() {
    let morph = expanded_agreement_lexicon();
    let analysis = AnalysisContext::new("новый служебный локальная схема", &morph);
    let issues = run_detector(&expanded_rule(), &ctx(&analysis)).unwrap();
    assert!(!issues.is_empty(), "{issues:?}");
    assert!(
        issues.iter().all(|issue| issue.replacement.is_none()),
        "{issues:?}"
    );
}

#[test]
fn expanded_allows_known_latin_label_only_when_russian_noun_is_head() {
    let morph = expanded_agreement_lexicon();
    let analysis = AnalysisContext::new("новый API схема", &morph);
    let issues = run_detector(&expanded_rule(), &ctx(&analysis)).unwrap();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].replacement.as_deref(), Some("новая API схема"));

    for text in ["новая API схема", "новая config_id схема", "новая API"] {
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&expanded_rule(), &ctx(&analysis)).unwrap();
        assert!(issues.is_empty(), "{text}: {issues:?}");
    }
}

#[test]
fn expanded_postposed_modifier_requires_comma_delimited_attributive_shape() {
    let morph = expanded_agreement_lexicon();
    let analysis = AnalysisContext::new("Схема, новый, уже опубликована.", &morph);
    let issues = run_detector(&expanded_rule(), &ctx(&analysis)).unwrap();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].replacement.as_deref(), Some("Схема, новая"));

    for text in ["Схема новый.", "Схема, новый."] {
        let analysis = AnalysisContext::new(text, &morph);
        assert!(
            run_detector(&expanded_rule(), &ctx(&analysis))
                .unwrap()
                .is_empty(),
            "{text}"
        );
    }
}

#[test]
fn expanded_excludes_participles_indeclinables_names_abbreviations_and_pos_homonyms() {
    let morph = expanded_agreement_lexicon();
    for text in [
        "новый загруженный схема",
        "новый важная пальто",
        "новый важная Саша",
        "новый важная СУБД",
        "новый больной схема",
        "новый важная печь",
    ] {
        let analysis = AnalysisContext::new(text, &morph);
        let issues = run_detector(&expanded_rule(), &ctx(&analysis)).unwrap();
        assert!(issues.is_empty(), "{text}: {issues:?}");
    }
}

#[test]
fn expanded_does_not_duplicate_basic_modifier_edge() {
    let morph = expanded_agreement_lexicon();
    let analysis = AnalysisContext::new("новый схема", &morph);
    assert!(run_detector(&expanded_rule(), &ctx(&analysis)).unwrap().is_empty());
}
