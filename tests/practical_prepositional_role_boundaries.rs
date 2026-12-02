use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
use std::path::PathBuf;

#[test]
fn prepositional_complements_do_not_claim_following_nominal_or_governed_slot() {
    const MOD: &str = "ru.grammar.nominal_group_modifier_agreement_basic";
    const ADJ: &str = "ru.grammar.short_adjective_government";
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let morph = MorphLexicon::parse_tsv(concat!(
        "в\tв\tPREP\tindecl\n",
        "целом\tцелый\tADJ\tgender=neut|number=sing|case=prep|adj_form=full\n",
        "новый\tновый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "новая\tновый\tADJ\tgender=fem|number=sing|case=nom|adj_form=full\n",
        "конфигурация\tконфигурация\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        "сервер\tсервер\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        "доступен\tдоступный\tADJ\tgender=masc|number=sing|adj_form=short\n",
        "при\tпри\tPREP\tindecl\n",
        "при\tпря\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n",
        "работе\tработа\tNOUN\tgender=fem|number=sing|case=prep|animacy=inan\n",
        "работу\tработа\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n",
        "пользователю\tпользователь\tNOUN\tgender=masc|number=sing|case=dat|animacy=anim\n",
        "пользователя\tпользователь\tNOUN\tgender=masc|number=sing|case=gen|animacy=anim\n",
    ));
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    for text in [
        "В целом конфигурация",
        "В целом новая конфигурация",
        "Сервер доступен при работе",
        "Сервер доступен пользователю",
    ] {
        let issues = checker
            .check_with_options(text, &options)
            .unwrap()
            .into_issues();
        assert!(
            !issues.iter().any(|i| i.rule_id == MOD || i.rule_id == ADJ),
            "{text}: {issues:?}"
        );
    }
    for (text, rule, expected) in [
        (
            "В целом новый конфигурация",
            MOD,
            "В целом новая конфигурация",
        ),
        (
            "Сервер доступен пользователя",
            ADJ,
            "Сервер доступен пользователю",
        ),
    ] {
        let issues = checker
            .check_with_options(text, &options)
            .unwrap()
            .into_issues();
        let issue = issues
            .iter()
            .find(|i| i.rule_id == rule)
            .unwrap_or_else(|| panic!("{text}: {issues:?}"));
        assert_eq!(
            format!(
                "{}{}{}",
                &text[..issue.span.start],
                issue.replacement.as_deref().expect("exact correction"),
                &text[issue.span.end..]
            ),
            expected
        );
    }
    let issues = checker
        .check_with_options("Сервер доступен при работу", &options)
        .unwrap()
        .into_issues();
    assert!(!issues.iter().any(|i| i.rule_id == ADJ), "{issues:?}");
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id.as_str().starts_with("ru.grammar.preposition_")),
        "{issues:?}"
    );
}
