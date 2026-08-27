use orthos::{CheckOptions, Checker, Corpus, Profile, RuleId};
use std::path::PathBuf;

fn checker() -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    Checker::new(Corpus::load_dir(root.join("rules")).expect("corpus loads"))
}

fn strict_rule(rule_id: &str) -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options.rule_filter.include_rule_ids = [RuleId::new(rule_id).expect("valid rule id")]
        .into_iter()
        .collect();
    options
}

fn has_rule(checker: &Checker, text: &str, rule_id: &str) -> bool {
    checker
        .check_with_options(text, &strict_rule(rule_id))
        .expect("checker succeeds")
        .into_issues()
        .iter()
        .any(|issue| issue.rule_id == rule_id)
}

#[test]
fn practical_maps_ignore_metalinguistic_quoted_error_mentions() {
    let checker = checker();
    for (rule_id, text) in [
        (
            "ru.grammar.common_klast_lozhit_forms",
            "Лингвист привёл просторечный пример «ложить книгу на стол».",
        ),
        (
            "ru.grammar.common_irregular_imperative_forms",
            "В статье форма «ехай» помечена как ненормативная.",
        ),
        (
            "ru.grammar.irregular_verb_forms_diagnostic_only",
            "Словарь приводит форму «победю» только как пример речевой ошибки.",
        ),
        (
            "ru.grammar.context_paronym_odet_nadet",
            "В учебнике выражение «одеть пальто» дано в разделе типичных ошибок.",
        ),
    ] {
        assert!(
            !has_rule(&checker, text, rule_id),
            "metalinguistic quoted mention must stay clean for {rule_id}: {text}"
        );
    }
}

#[test]
fn practical_maps_still_check_unquoted_and_direct_speech_errors() {
    let checker = checker();
    for (rule_id, plain, direct_speech) in [
        (
            "ru.grammar.common_klast_lozhit_forms",
            "Не надо ложить книгу на стол.",
            "Он приказал: «Не надо ложить книгу на стол».",
        ),
        (
            "ru.grammar.common_irregular_imperative_forms",
            "Ехай домой после работы.",
            "Он крикнул: «Ехай домой после работы!»",
        ),
        (
            "ru.grammar.context_paronym_odet_nadet",
            "Нужно одеть пальто перед выходом.",
            "Мама сказала: «Нужно одеть пальто перед выходом».",
        ),
    ] {
        assert!(
            has_rule(&checker, plain, rule_id),
            "plain error must be detected: {plain}"
        );
        assert!(
            has_rule(&checker, direct_speech, rule_id),
            "ordinary direct speech must remain checkable: {direct_speech}"
        );
    }
}

#[test]
fn one_weak_metalinguistic_cue_does_not_suppress_direct_speech() {
    let checker = checker();
    let rule_id = "ru.grammar.common_irregular_imperative_forms";
    let text = "В статье герой сказал: «Ехай домой после работы!»";
    assert!(
        has_rule(&checker, text, rule_id),
        "a publication cue alone must not suppress actual quoted speech"
    );
}
