use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
use std::path::PathBuf;

const BASIC: &str = "ru.grammar.subject_predicate_agreement_basic";
const ORDER: &str = "ru.grammar.subject_predicate_order_expanded";
const MODIFIER: &str = "ru.grammar.nominal_modifier_agreement_expanded";

fn checker() -> Checker {
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let morph = MorphLexicon::parse_tsv(concat!(
        "конфигурация\tконфигурация\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        "прокси\tпрокси\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan|indecl\n",
        "прокси\tпрокси\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan|indecl\n",
        "изменилась\tизмениться\tVERB\tgender=fem|number=sing|tense=past|verb_form=finite|intr\n",
        "изменился\tизмениться\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|intr\n",
        "параметры\tпараметр\tNOUN\tgender=masc|number=plur|case=acc|animacy=inan\n",
        "для\tдля\tPREP\tindecl\n",
        "которых\tкоторый\tADJ\tnumber=plur|case=gen|adj_form=full|Apro\n",
        "новая\tновый\tADJ\tgender=fem|number=sing|case=nom|adj_form=full\n",
        "новый\tновый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "документация\tдокументация\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        "готова\tготовый\tADJ\tgender=fem|number=sing|adj_form=short\n",
    ));
    Checker::with_morph_lexicon(corpus, morph)
}

fn options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

#[test]
fn indeclinable_dependent_does_not_override_earlier_compatible_subject() {
    let checker = checker();
    for text in [
        "Конфигурация прокси изменилась вчера.",
        "Прокси изменился вчера.",
    ] {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        assert!(
            !issues
                .iter()
                .any(|i| i.rule_id == BASIC || i.rule_id == ORDER),
            "{text}: {issues:?}"
        );
    }
    for text in [
        "Прокси изменилась вчера.",
        "Конфигурация. Прокси изменилась вчера.",
        "Конфигурация\n\nПрокси изменилась вчера.",
    ] {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        assert!(
            issues.iter().any(|i| i.rule_id == BASIC),
            "{text}: {issues:?}"
        );
    }
}

#[test]
fn relative_pronoun_is_not_a_modifier_of_clause_body_subject() {
    let checker = checker();
    let clean = "Параметры, для которых новая API документация готова.";
    let dirty = "Параметры, для которых новый API документация готова.";
    let issues = checker
        .check_with_options(clean, &options())
        .unwrap()
        .into_issues();
    assert!(!issues.iter().any(|i| i.rule_id == MODIFIER), "{issues:?}");
    let issues = checker
        .check_with_options(dirty, &options())
        .unwrap()
        .into_issues();
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == MODIFIER && dirty[i.span.start..i.span.end].starts_with("новый")),
        "{issues:?}"
    );
    assert!(
        !issues.iter().any(
            |i| i.rule_id == MODIFIER && dirty[i.span.start..i.span.end].starts_with("которых")
        ),
        "{issues:?}"
    );
}

#[test]
fn relative_conflict_across_all_local_antecedents_does_not_authorize_guessing() {
    const RELATIVE: &str = "ru.grammar.relative_pronoun_antecedent_agreement_basic";
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let morph = MorphLexicon::parse_tsv(concat!(
        "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        "редактор\tредактор\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        "описывает\tописывать\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite|tran\n",
        "параметры\tпараметр\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n",
        "параметры\tпараметр\tNOUN\tgender=masc|number=plur|case=acc|animacy=inan\n",
        "для\tдля\tPREP\tindecl\n",
        "которого\tкоторый\tADJ\tgender=masc|number=sing|case=gen|adj_form=full\n",
        "которой\tкоторый\tADJ\tgender=fem|number=sing|case=gen|adj_form=full\n",
        "которых\tкоторый\tADJ\tnumber=plur|case=gen|adj_form=full\n",
        "новая\tновый\tADJ\tgender=fem|number=sing|case=nom|adj_form=full\n",
        "версия\tверсия\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        "работает\tработать\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite|intr\n",
    ));
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let wrong = "Система описывает параметры, для которого новая версия работает.";
    let issues = checker
        .check_with_options(wrong, &options())
        .unwrap()
        .into_issues();
    let issue = issues
        .iter()
        .find(|i| i.rule_id == RELATIVE)
        .unwrap_or_else(|| panic!("{issues:?}"));
    assert!(issue.replacement.is_none(), "{issue:?}");
    assert_eq!(
        issue.proof.as_ref().unwrap().conflict().unwrap().kind,
        "RelativePronounAntecedentAlternatives"
    );
    assert_eq!(
        issue
            .proof
            .as_ref()
            .unwrap()
            .facts()
            .iter()
            .filter(|f| f.key == "antecedent_alternative_conflict")
            .count(),
        2
    );
    for text in [
        "Система описывает параметры, для которых новая версия работает.",
        "Система описывает параметры, для которой новая версия работает.",
        "Редактор описывает параметры, для которого новая версия работает.",
        "Система описывает параметры, для которого\n\nНовая версия работает.",
    ] {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        assert!(
            !issues.iter().any(|i| i.rule_id == RELATIVE),
            "{text}: {issues:?}"
        );
    }
}
