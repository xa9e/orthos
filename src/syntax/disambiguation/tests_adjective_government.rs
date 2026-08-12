    #[test]
    fn adjective_direct_government_resolves_case_homonym() {
        let tsv = "рад\tрад\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             цели\tцель\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
             цели\tцель\tNOUN\tgender=fem|number=sing|case=dat|animacy=inan\n";
        let (readings, trace) = run("рад цели", tsv);

        assert_eq!(readings[2].len(), 1);
        assert_eq!(readings[2][0].features.case, Some(crate::morph::Case::Dative));
        assert!(trace.eliminations.iter().any(|elimination| {
            elimination.constraint == DisambiguationConstraint::AdjectiveCaseGovernment
                && elimination.token_index == crate::analysis::TokenIndex::new(2)
                && elimination.evidence_form == "рад"
                && elimination.eliminated_features.contains("case=gen")
        }));
    }

    #[test]
    fn adjective_direct_government_preserves_possible_postverbal_subject() {
        let tsv = "полон\tполный\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             зал\tзал\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
             зал\tзал\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n";
        let (_readings, trace) = run("полон зал", tsv);

        assert!(trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::AdjectiveCaseGovernment
                || !elimination.eliminated_features.contains("case=nom")
        }));
    }

    #[test]
    fn adjective_prepositional_government_narrows_case_beyond_preposition() {
        let tsv = "уверен\tуверенный\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             в\tв\tPREP\tindecl\n\
             проект\tпроект\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
             проект\tпроект\tNOUN\tgender=masc|number=sing|case=prep|animacy=inan\n";
        let (readings, trace) = run("уверен в проект", tsv);

        assert_eq!(readings[4].len(), 1);
        assert_eq!(
            readings[4][0].features.case,
            Some(crate::morph::Case::Prepositional)
        );
        assert!(trace.eliminations.iter().any(|elimination| {
            elimination.constraint == DisambiguationConstraint::AdjectiveCaseGovernment
                && elimination.token_index == crate::analysis::TokenIndex::new(4)
                && elimination.eliminated_features.contains("case=acc")
        }));
    }

    #[test]
    fn adjective_prepositional_government_requires_modeled_preposition() {
        let tsv = "уверен\tуверенный\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             на\tна\tPREP\tindecl\n\
             проект\tпроект\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
             проект\tпроект\tNOUN\tgender=masc|number=sing|case=prep|animacy=inan\n";
        let (_readings, trace) = run("уверен на проект", tsv);

        assert!(trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::AdjectiveCaseGovernment
        }));
    }

    #[test]
    fn adjective_prepositional_government_preserves_real_error() {
        let tsv = "уверен\tуверенный\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             в\tв\tPREP\tindecl\n\
             проектом\tпроект\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n";
        let (readings, trace) = run("уверен в проектом", tsv);

        assert_eq!(readings[4].len(), 1);
        assert!(trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::AdjectiveCaseGovernment
        }));
    }

    #[test]
    fn adjective_valency_does_not_prune_locative_adjunct_for_untrusted_frame() {
        let tsv = "похож\tпохожий\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             на\tна\tPREP\tindecl\n\
             фотографии\tфотография\tNOUN\tgender=fem|number=sing|case=prep|animacy=inan\n\
             фотографии\tфотография\tNOUN\tgender=fem|number=plur|case=acc|animacy=inan\n";
        let (readings, trace) = run("похож на фотографии", tsv);

        assert!(readings[4]
            .iter()
            .any(|analysis| analysis.features.case == Some(crate::morph::Case::Prepositional)));
        assert!(trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::AdjectiveCaseGovernment
                || elimination.evidence_form != "похож"
        }));
    }

    #[test]
    fn adjective_valency_does_not_claim_temporal_adjunct_for_untrusted_frame() {
        let tsv = "согласен\tсогласный\tADJ\tgender=masc|number=sing|adj_form=short|degree=pos\n\
             с\tс\tPREP\tindecl\n\
             утра\tутро\tNOUN\tgender=neut|number=sing|case=gen|animacy=inan\n\
             работать\tработать\tVERB\tverb_form=infinitive|aspect=impf\n";
        let (_readings, trace) = run("согласен с утра работать", tsv);

        assert!(trace.eliminations.iter().all(|elimination| {
            elimination.constraint != DisambiguationConstraint::AdjectiveCaseGovernment
                || elimination.evidence_form != "согласен"
        }));
    }
