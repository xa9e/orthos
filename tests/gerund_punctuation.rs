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

#[test]
fn expanded_rule_handles_postposed_medial_and_single_gerunds() {
    let morph = MorphLexicon::parse_tsv(
        "студент\tстудент\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
         ушёл\tуйти\tVERB\tgender=masc|number=sing|tense=past|mood=ind|aspect=perf\n\
         закончив\tзакончить\tGRND\tverb_form=gerund|aspect=perf\n\
         работу\tработа\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
         подумав\tподумать\tGRND\tverb_form=gerund|aspect=perf\n\
         инженер\tинженер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
         проверив\tпроверить\tGRND\tverb_form=gerund|aspect=perf\n\
         конфиг\tконфиг\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
         перезапустил\tперезапустить\tVERB\tgender=masc|number=sing|tense=past|mood=ind|aspect=perf\n\
         сервис\tсервис\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
         улыбаясь\tулыбаться\tGRND\tverb_form=gerund|aspect=imperf\n\
         вошёл\tвойти\tVERB\tgender=masc|number=sing|tense=past|mood=ind|aspect=perf\n",
    );
    let checker = checker_with(morph);

    for text in [
        "Студент ушёл закончив работу.",
        "Студент ушёл подумав.",
        "Инженер перезапустил сервис проверив конфиг.",
        "Инженер проверив конфиг, перезапустил сервис.",
        "Инженер, проверив конфиг перезапустил сервис.",
        "Студент улыбаясь, вошёл.",
        "Студент, улыбаясь вошёл.",
    ] {
        let result = checker.check_with_options(text, &strict_options()).unwrap();
        let issue = result
            .issues()
            .iter()
            .find(|issue| issue.rule_id == "ru.punctuation.gerund_clause_comma_expanded")
            .unwrap_or_else(|| {
                panic!(
                    "expanded gerund comma expected for {text}: {:?}",
                    result.issues()
                )
            });
        assert_eq!(issue.replacement.as_deref(), Some(", "), "{text}");
        let proof = issue
            .proof
            .as_ref()
            .expect("expanded gerund punctuation proof");
        assert!(proof.is_actionable(), "{text}");
        assert!(
            proof.facts().iter().any(|fact| fact.key == "gerund"),
            "{text}"
        );
        assert!(
            proof.facts().iter().any(|fact| fact.key == "main_subject"),
            "{text}"
        );
        assert!(
            proof
                .facts()
                .iter()
                .any(|fact| fact.key == "main_predicate"),
            "{text}"
        );
    }
}

#[test]
fn expanded_rule_abstains_on_adverbialized_fixed_ambiguous_and_nested_uses() {
    let morph = MorphLexicon::parse_tsv(
        "студент\tстудент\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
         работал\tработать\tVERB\tgender=masc|number=sing|tense=past|mood=ind|aspect=imperf\n\
         молча\tмолчать\tGRND\tverb_form=gerund|aspect=imperf\n\
         не\tне\tPART\tindecl\n\
         покладая\tпокладать\tGRND\tverb_form=gerund|aspect=imperf\n\
         рук\tрука\tNOUN\tgender=fem|number=plur|case=gen|animacy=inan\n\
         засучив\tзасучить\tGRND\tverb_form=gerund|aspect=perf\n\
         рукава\tрукав\tNOUN\tgender=masc|number=plur|case=acc|animacy=inan\n\
         спустя\tспустить\tGRND\tverb_form=gerund|aspect=perf\n\
         спустя\tспустя\tPREP\tindecl\n\
         инженер\tинженер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
         сообщил\tсообщить\tVERB\tgender=masc|number=sing|tense=past|mood=ind|aspect=perf\n\
         проверив\tпроверить\tGRND\tverb_form=gerund|aspect=perf\n\
         что\tчто\tCONJ\tindecl\n\
         система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n\
         работает\tработать\tVERB\tnumber=sing|person=3|tense=pres|mood=ind|aspect=imperf\n",
    );
    let checker = checker_with(morph);

    for text in [
        "Студент работал молча.",
        "Студент работал не покладая рук.",
        "Студент работал засучив рукава.",
        "Студент работал спустя рукава.",
        "Инженер сообщил проверив что система работает.",
    ] {
        let result = checker.check_with_options(text, &strict_options()).unwrap();
        assert!(
            result
                .issues()
                .iter()
                .all(|issue| issue.rule_id != "ru.punctuation.gerund_clause_comma_expanded"),
            "unsafe expanded gerund comma for {text}: {:?}",
            result.issues()
        );
    }
}

#[test]
fn expanded_rule_leaves_preposed_case_to_existing_initial_seed() {
    let morph = MorphLexicon::parse_tsv(
        "улыбаясь\tулыбаться\tGRND\tverb_form=gerund|aspect=imperf\n\
         студент\tстудент\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n\
         вошёл\tвойти\tVERB\tgender=masc|number=sing|tense=past|mood=ind|aspect=perf\n",
    );
    let checker = checker_with(morph);
    let result = checker
        .check_with_options("Улыбаясь студент вошёл.", &strict_options())
        .unwrap();

    assert!(
        result
            .issues()
            .iter()
            .any(|issue| issue.rule_id == "ru.punctuation.initial_gerund_comma_basic")
    );
    assert!(
        result
            .issues()
            .iter()
            .all(|issue| issue.rule_id != "ru.punctuation.gerund_clause_comma_expanded")
    );
}
