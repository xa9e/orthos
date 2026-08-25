use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
use std::path::PathBuf;

fn strict_options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

fn checker_with(morph: MorphLexicon) -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    Checker::with_morph_lexicon(corpus, morph)
}

#[test]
fn supports_postposed_subject_and_imperative_without_verb_form() {
    let morph = MorphLexicon::parse_tsv(
        "закончив\tзакончить\tGRND\tverb_form=gerund|aspect=perf\n\
         работу\tработа\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
         ушёл\tуйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind|aspect=perf\n\
         инженер\tинженер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
         проверив\tпроверить\tGRND\tverb_form=gerund|aspect=perf\n\
         конфиг\tконфиг\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
         перезапустите\tперезапустить\tVERB\tnumber=plur|person=2|mood=imp|aspect=perf\n\
         сервис\tсервис\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n",
    );
    let checker = checker_with(morph);

    let postposed = checker
        .check_with_options("Закончив работу ушёл инженер.", &strict_options())
        .unwrap();
    let issue = postposed
        .issues()
        .iter()
        .find(|issue| issue.rule_id == "ru.punctuation.initial_gerund_comma_basic")
        .expect("postposed subject should prove the main finite clause");
    assert_eq!(issue.replacement.as_deref(), Some(", "));
    let proof = issue.proof.as_ref().expect("gerund punctuation proof");
    assert!(proof.is_actionable());
    assert!(proof.facts().iter().any(|fact| {
        fact.key == "main_predicate" && fact.value.eq_ignore_ascii_case("ушёл")
    }));
    assert!(proof.facts().iter().any(|fact| {
        fact.key == "main_subject" && fact.value.eq_ignore_ascii_case("инженер")
    }));

    let imperative = checker
        .check_with_options("Проверив конфиг перезапустите сервис.", &strict_options())
        .unwrap();
    let issue = imperative
        .issues()
        .iter()
        .find(|issue| issue.rule_id == "ru.punctuation.initial_gerund_comma_basic")
        .expect("proven imperative should not require an explicit verb_form tag");
    assert_eq!(issue.replacement.as_deref(), Some(", "));
    let proof = issue.proof.as_ref().expect("gerund punctuation proof");
    assert!(proof.is_actionable());
    assert!(proof.facts().iter().any(|fact| {
        fact.key == "main_predicate" && fact.value.eq_ignore_ascii_case("перезапустите")
    }));
    assert!(proof.facts().iter().all(|fact| fact.key != "main_subject"));
}

#[test]
fn abstains_across_clause_boundary_and_for_lexicalized_or_ambiguous_forms() {
    let morph = MorphLexicon::parse_tsv(
        "проверив\tпроверить\tGRND\tverb_form=gerund|aspect=perf\n\
         конфиг\tконфиг\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
         что\tчто\tCONJ\tindecl\n\
         система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
         работает\tработать\tVERB\tnumber=sing|person=3|tense=pres|mood=ind|aspect=imperf\n\
         инженер\tинженер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
         перезапустил\tперезапустить\tVERB\tgender=masc|number=sing|tense=past|mood=ind|aspect=perf\n\
         сервис\tсервис\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
         перезапустился\tперезапуститься\tVERB\tgender=masc|number=sing|tense=past|mood=ind|aspect=perf\n\
         сервис\tсервис\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
         сломя\tсломить\tGRND\tverb_form=gerund|aspect=perf\n\
         голову\tголова\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
         он\tон\tNPRO\tgender=masc|number=sing|case=nom|person=3\n\
         бежал\tбежать\tVERB\tgender=masc|number=sing|tense=past|mood=ind|aspect=imperf\n\
         спустя\tспустить\tGRND\tverb_form=gerund|aspect=perf\n\
         спустя\tспустя\tPREP\tindecl\n\
         рукава\tрукав\tNOUN\tgender=masc|number=plur|case=acc|animacy=inan\n\
         работал\tработать\tVERB\tgender=masc|number=sing|tense=past|mood=ind|aspect=imperf\n",
    );
    let checker = checker_with(morph);

    for text in [
        "Проверив что система работает инженер перезапустил сервис.",
        "Проверив конфиг сервис перезапустился.",
        "Сломя голову он бежал.",
        "Спустя рукава он работал.",
    ] {
        let result = checker.check_with_options(text, &strict_options()).unwrap();
        assert!(
            result
                .issues()
                .iter()
                .all(|issue| issue.rule_id != "ru.punctuation.initial_gerund_comma_basic"),
            "unsafe gerund comma for {text}: {:?}",
            result.issues()
        );
    }
}
