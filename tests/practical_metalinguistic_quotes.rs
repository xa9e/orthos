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

#[test]
fn quotation_scope_and_word_boundaries_preserve_real_speech() {
    let checker = checker();
    let rule = "ru.grammar.common_irregular_imperative_forms";
    for text in [
        "В статье обсуждали пример, но герой сказал: «Ехай домой!»",
        "Он хотел стать примером для других: «Ехай домой!»",
        "В словаре приведена форма «езжай», а герой приказал: «Ехай домой!»",
        "В учебнике форма «ехай» отмечена особо. Ехай домой!",
    ] {
        assert!(
            has_rule(&checker, text, rule),
            "real error was suppressed: {text}"
        );
    }
    assert!(!has_rule(
        &checker,
        "В словаре приведены слова «ехай» и «езжай».",
        rule
    ));
}

#[test]
fn phrase_map_preserves_utf8_byte_offsets_and_case() {
    let checker = checker();
    let rule = "ru.grammar.practical_government_obsudit_o";
    for (text, original, replacement) in [
        (
            "İstanbul: обсудить о проблеме.",
            "обсудить о проблеме",
            "обсудить проблему",
        ),
        (
            "Обсудить о проблеме нужно завтра.",
            "Обсудить о проблеме",
            "Обсудить проблему",
        ),
        (
            "ОБСУДИТЬ О ПРОБЛЕМЕ!",
            "ОБСУДИТЬ О ПРОБЛЕМЕ",
            "ОБСУДИТЬ ПРОБЛЕМУ",
        ),
        (
            "K и İ: обсудить о проблеме.",
            "обсудить о проблеме",
            "обсудить проблему",
        ),
    ] {
        let issues = checker
            .check_with_options(text, &strict_rule(rule))
            .unwrap()
            .into_issues();
        assert_eq!(issues.len(), 1, "{text}: {issues:?}");
        let issue = &issues[0];
        assert_eq!(&text[issue.span.start..issue.span.end], original);
        assert_eq!(issue.replacement.as_deref(), Some(replacement));
    }
}

#[test]
fn government_maps_cover_finite_verb_forms_without_flagging_correct_government() {
    let checker = checker();
    let rule = "ru.grammar.practical_government_obsudit_o";
    for (bad, good) in [
        (
            "Мы обсудили о проблеме утром.",
            "Мы обсудили проблему утром.",
        ),
        ("Обсудим о вопросе завтра.", "Обсудим вопрос завтра."),
        (
            "Они обсуждали о проблеме весь час.",
            "Они обсуждали проблему весь час.",
        ),
        (
            "Я обсуждаю о вопросе с коллегой.",
            "Я обсуждаю вопрос с коллегой.",
        ),
    ] {
        let issues = checker
            .check_with_options(bad, &strict_rule(rule))
            .unwrap()
            .into_issues();
        assert_eq!(issues.len(), 1, "{bad}: {issues:?}");
        let issue = &issues[0];
        let mut fixed = bad.to_owned();
        fixed.replace_range(
            issue.span.start..issue.span.end,
            issue.replacement.as_deref().unwrap(),
        );
        assert_eq!(fixed, good);
        assert!(!has_rule(&checker, good, rule));
    }
    for text in [
        "Мы говорили о проблеме утром.",
        "Они обсуждали доклад о проблеме весь час.",
        "Обсудим доклад о вопросе безопасности.",
    ] {
        assert!(!has_rule(&checker, text, rule));
    }
}

#[test]
fn coordinated_mentions_inherit_context_but_not_a_new_speech_clause() {
    let checker = checker();
    let rule = "ru.grammar.common_irregular_imperative_forms";
    let text = "В словаре приведены формы «езжай», «ехай» и «едь».";
    assert!(!has_rule(&checker, text, rule));
    let text = "В словаре приведена форма «езжай», а герой сказал: «Ехай домой!»";
    assert!(has_rule(&checker, text, rule));
}

#[test]
fn reflexive_ending_heuristic_does_not_cross_punctuation_boundaries() {
    let checker = checker();
    let rule = "ru.orthography.tsya_tsya_context_heuristic";
    for text in [
        "Можно? Учится ребёнок.",
        "Он? Учиться никогда не поздно.",
        "Можно: учится ребёнок.",
        "Нужно\nУчится ребёнок.",
    ] {
        assert!(!has_rule(&checker, text, rule), "{text}");
    }
    for text in ["Надо учится.", "Он учиться."] {
        assert!(has_rule(&checker, text, rule), "{text}");
    }
}
