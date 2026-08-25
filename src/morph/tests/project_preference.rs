    #[test]
    fn project_preference_preserves_unanimous_external_lexical_verb_grammemes() {
        let mut lexicon = MorphLexicon::parse_tsv_with_metadata(
            "использует\tиспользовать\tVERB\ttran|number=sing|person=3|tense=pres|mood=ind|verb_form=finite\texternal:use\texternal:use:p\texternal\n",
            DictionaryMetadata::curated_project("external", "External fixture"),
        )
        .unwrap();
        let project = MorphLexicon::parse_tsv_with_metadata(
            "использует\tиспользовать\tVERB\tnumber=sing|person=3|tense=pres|mood=ind|verb_form=finite\tproject:use\tproject:use:p\tproject.test\n",
            DictionaryMetadata::curated_project("project.test", "Project fixture"),
        )
        .unwrap();
        lexicon.merge(project);

        let preferred = prefer_project_analyses(lexicon.analyze("использует"));
        assert_eq!(preferred.len(), 1);
        assert!(
            preferred[0]
                .features
                .grammemes
                .contains(&Grammeme::Transitive)
        );
    }

    #[test]
    fn project_preference_does_not_inherit_conflicting_external_transitivity() {
        let mut lexicon = MorphLexicon::parse_tsv_with_metadata(
            "делает\tделать\tVERB\ttran|number=sing|person=3|verb_form=finite\texternal:do:1\texternal:do:p\texternal\n\
             делает\tделать\tVERB\tintr|number=sing|person=3|verb_form=finite\texternal:do:2\texternal:do:p\texternal\n",
            DictionaryMetadata::curated_project("external", "External fixture"),
        )
        .unwrap();
        let project = MorphLexicon::parse_tsv_with_metadata(
            "делает\tделать\tVERB\tnumber=sing|person=3|verb_form=finite\tproject:do\tproject:do:p\tproject.test\n",
            DictionaryMetadata::curated_project("project.test", "Project fixture"),
        )
        .unwrap();
        lexicon.merge(project);

        let preferred = prefer_project_analyses(lexicon.analyze("делает"));
        assert_eq!(preferred.len(), 1);
        assert!(!preferred[0].features.grammemes.contains(&Grammeme::Transitive));
        assert!(!preferred[0].features.grammemes.contains(&Grammeme::Intransitive));
    }

#[test]
fn specific_inflection_preference_drops_only_untyped_animacy_duplicate() {
    let analyses = vec![
        MorphAnalysis::new(
            "этот",
            "этот",
            PartOfSpeech::Adjective,
            MorphFeatures::parse("gender=masc|number=sing|case=acc|animacy=inan"),
        ),
        MorphAnalysis::new(
            "этот",
            "этот",
            PartOfSpeech::Adjective,
            MorphFeatures::parse("gender=masc|number=sing|case=acc"),
        ),
        MorphAnalysis::new(
            "этот",
            "этот",
            PartOfSpeech::Adjective,
            MorphFeatures::parse("gender=masc|number=sing|case=nom"),
        ),
    ];
    let preferred = prefer_specific_inflection_analyses(analyses);
    assert_eq!(preferred.len(), 2);
    assert!(preferred.iter().any(|analysis| {
        analysis.features.case == Some(Case::Accusative)
            && analysis.features.animacy == Some(Animacy::Inanimate)
    }));
    assert!(preferred
        .iter()
        .any(|analysis| analysis.features.case == Some(Case::Nominative)));
}

#[test]
fn specific_inflection_preference_keeps_genuinely_unknown_animacy() {
    let analyses = vec![MorphAnalysis::new(
        "тестовый",
        "тестовый",
        PartOfSpeech::Adjective,
        MorphFeatures::parse("gender=masc|number=sing|case=acc"),
    )];
    assert_eq!(prefer_specific_inflection_analyses(analyses).len(), 1);
}
