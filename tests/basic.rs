use orthos::{CheckOptions, Checker, Corpus, Profile};
use pretty_assertions::assert_eq;
use std::path::PathBuf;

#[path = "basic/grammar_models.rs"]
mod grammar_models;

fn checker() -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    Checker::new(corpus)
}

fn strict_options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

#[test]
fn corpus_loads() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    assert!(corpus.rules().len() >= 45);
    assert!(corpus.implemented_rules().count() >= 25);
}

#[test]
fn detects_space_before_punctuation() {
    let issues = checker().check("Привет , мир !").unwrap();
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == "ru.punctuation.no_space_before_mark")
    );
}

#[test]
fn detects_missing_space_after_punctuation() {
    let issues = checker().check("Привет,мир.").unwrap();
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == "ru.punctuation.missing_space_after_mark")
    );
}

#[test]
fn numeric_separators_do_not_trigger_missing_space_after_punctuation() {
    let issues = checker()
        .check("Версия 1.2; значение 1,5; лимит 250,000.")
        .unwrap();
    assert!(
        !issues
            .iter()
            .any(|issue| { issue.rule_id == "ru.punctuation.missing_space_after_mark" })
    );
}

#[test]
fn detects_repeated_word() {
    let issues = checker().check("Это это ошибка.").unwrap();
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == "ru.grammar.repeated_word")
    );
}

#[test]
fn detects_missing_hyphen_particle() {
    let issues = checker().check("Кто то пришёл.").unwrap();
    let issue = issues
        .iter()
        .find(|i| i.rule_id == "ru.orthography.particle_to_libo_nibud_hyphen")
        .expect("missing particle issue");
    assert_eq!(issue.replacement.as_deref(), Some("Кто-то"));
}

#[test]
fn detects_pol_compound_missing_hyphen() {
    let issues = checker()
        .check("Пол лимона осталось. Пол чайной ложки хватит.")
        .unwrap();
    let issue = issues
        .iter()
        .find(|i| i.rule_id == "ru.orthography.pol_hyphen_missing_basic")
        .expect("missing pol-compound hyphen issue");
    assert_eq!(issue.replacement.as_deref(), Some("Пол-лимона"));
    assert_eq!(
        issues
            .iter()
            .filter(|i| i.rule_id == "ru.orthography.pol_hyphen_missing_basic")
            .count(),
        1
    );
}

#[test]
fn detects_heuristic_missing_comma_before_subordinator() {
    let issues = checker()
        .check_with_options("Я знаю что он придёт.", &strict_options())
        .unwrap()
        .into_issues();
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == "ru.punctuation.comma_before_subordinator_basic")
    );
}

#[test]
fn detects_donor_orthography_rules() {
    let issues = checker()
        .check("Мaма сказала: я незнаю, но надо учится.")
        .unwrap();
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == "ru.orthography.mixed_alphabet_word")
    );
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == "ru.orthography.ne_common_confusables")
    );
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == "ru.orthography.tsya_tsya_context_heuristic")
    );
}

#[test]
fn strict_profile_excludes_demo_agreement_rule() {
    let issues = checker()
        .check_with_options("красивый машина", &strict_options())
        .unwrap()
        .into_issues();
    assert!(
        !issues
            .iter()
            .any(|issue| issue.rule_id == "ru.grammar.adj_noun_agreement_demo")
    );
}

#[test]
fn detects_phrase_seed_rules() {
    let mut options = strict_options();
    options.rule_filter.include_rule_ids.extend([
        orthos::RuleId::new("ru.style.pleonasm_phrase_seed").unwrap(),
        orthos::RuleId::new("ru.grammar.preposition_case_phrase_seed").unwrap(),
    ]);
    let issues = checker()
        .check_with_options(
            "Открылась свободная вакансия. Согласно приказа, встреча перенесена.",
            &options,
        )
        .unwrap()
        .into_issues();
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == "ru.style.pleonasm_phrase_seed")
    );
    assert!(
        issues
            .iter()
            .any(|i| i.rule_id == "ru.grammar.preposition_case_phrase_seed")
    );
}

#[test]
fn detects_prefix_final_z_s_assimilation() {
    let issues = checker()
        .check("Он хочет разсказать и потом расбить лёд.")
        .unwrap();
    let replacements: Vec<_> = issues
        .iter()
        .filter(|i| i.rule_id == "ru.orthography.prefix_final_s_z")
        .map(|i| i.replacement.as_deref())
        .collect();

    assert!(replacements.contains(&Some("рассказать")));
    assert!(replacements.contains(&Some("разбить")));
}

#[test]
fn detects_expanded_word_formation_orthography_without_touching_boundaries() {
    let text = "индикатор мигает жолтым цветом; нужно разпаковать архив и включить безпроводной режим; `безшовный` разпак_mode Разпак жолтым_mode.";
    let issues = checker()
        .check_with_options(text, &strict_options())
        .unwrap()
        .into_issues();

    let sibilant_issues = issues
        .iter()
        .filter(|i| i.rule_id == "ru.orthography.o_yo_after_sibilants_adjective_forms_expanded")
        .collect::<Vec<_>>();
    assert_eq!(sibilant_issues.len(), 1);
    assert_eq!(sibilant_issues[0].replacement.as_deref(), Some("жёлтым"));

    let prefix_replacements = issues
        .iter()
        .filter(|i| i.rule_id == "ru.orthography.prefix_final_s_z")
        .filter_map(|i| i.replacement.as_deref())
        .collect::<Vec<_>>();
    assert_eq!(prefix_replacements.len(), 2);
    assert!(prefix_replacements.contains(&"распаковать"));
    assert!(prefix_replacements.contains(&"беспроводной"));
    assert!(!prefix_replacements.contains(&"бесшовный"));
    assert!(!prefix_replacements.contains(&"распак"));
}

#[test]
fn expanded_sibilant_rule_handles_reviewed_inflections() {
    let issues = checker()
        .check_with_options("Сравнили чорного кота и жолтую метку.", &strict_options())
        .unwrap()
        .into_issues();
    let replacements = issues
        .iter()
        .filter(|i| i.rule_id == "ru.orthography.o_yo_after_sibilants_adjective_forms_expanded")
        .filter_map(|i| i.replacement.as_deref())
        .collect::<Vec<_>>();
    assert_eq!(replacements.len(), 2);
    assert!(replacements.contains(&"чёрного"));
    assert!(replacements.contains(&"жёлтую"));
}

#[test]
fn expanded_sibilant_rule_preserves_e_and_unknown_tokens() {
    let issues = checker()
        .check_with_options(
            "индикатор мигает желтым цветом; модуль жолтограф не меняется; Чорнов и Жолтым остаются именами.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    assert!(
        !issues
            .iter()
            .any(|i| i.rule_id == "ru.orthography.o_yo_after_sibilants_adjective_forms_expanded")
    );
}

#[test]
fn detects_basic_preposition_government() {
    let issues = checker()
        .check_with_options(
            "К дом пришёл курьер. К дому пришёл курьер.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    let issue = issues
        .iter()
        .find(|i| i.rule_id == "ru.grammar.preposition_government_basic")
        .expect("preposition government issue");
    assert_eq!(issue.replacement.as_deref(), Some("К дому"));
}

#[test]
fn detects_basic_subject_predicate_agreement() {
    let issues = checker()
        .check_with_options("Девочка пришёл. Дети пришли.", &strict_options())
        .unwrap()
        .into_issues();
    let issue = issues
        .iter()
        .find(|i| i.rule_id == "ru.grammar.subject_predicate_agreement_basic")
        .expect("subject-predicate agreement issue");
    assert_eq!(issue.replacement.as_deref(), Some("Девочка пришла"));
    assert!(
        issue
            .suggestion
            .as_deref()
            .is_some_and(|text| text.contains("сказуемого"))
    );
}

#[test]
fn detects_basic_verb_government_without_guessing_between_valid_cases() {
    let issues = checker()
        .check_with_options(
            "Ждать ответу нельзя. Ждать ответа можно.",
            &strict_options(),
        )
        .unwrap()
        .into_issues();
    let issue = issues
        .iter()
        .find(|i| i.rule_id == "ru.grammar.verb_government_basic")
        .expect("verb government issue");
    assert_eq!(issue.replacement, None);
    assert!(
        issue
            .suggestion
            .as_deref()
            .is_some_and(|text| text.contains("глаголе"))
    );
}

#[test]
fn missing_space_after_period_distinguishes_cyrillic_words_from_initials() {
    let checker = checker();
    let rule = "ru.punctuation.missing_space_after_mark";
    for (input, expected) in [
        ("Сервис.Ошибка устранена.", "Сервис. Ошибка устранена."),
        (
            "Дождь закончился.Поезд отправился.",
            "Дождь закончился. Поезд отправился.",
        ),
        (
            "Система готова.Ёмкость проверена.",
            "Система готова. Ёмкость проверена.",
        ),
        (
            "Он сказал, что это я.Он ушёл.",
            "Он сказал, что это я. Он ушёл.",
        ),
    ] {
        let issues = checker
            .check_with_options(input, &strict_options())
            .unwrap()
            .into_issues();
        let relevant: Vec<_> = issues.iter().filter(|i| i.rule_id == rule).collect();
        assert_eq!(relevant.len(), 1, "{input}: {issues:?}");
        let issue = relevant[0];
        assert_eq!(
            format!(
                "{}{}{}",
                &input[..issue.span.start],
                issue.replacement.as_deref().unwrap(),
                &input[issue.span.end..]
            ),
            expected
        );
    }
    // These are conservative suppression controls, not a claim that every
    // compact spelling follows a particular publication's typography.
    for input in [
        "А.С. Пушкин написал письмо.",
        "А. С. Пушкин написал письмо.",
        "В г. Алматы начался дождь.",
        "См. Раздел 2.",
        "В г.Москве прошла встреча.",
        "Версия 3.14 доступна.",
        "Метод Promise.all возвращает массив.",
        "Пакет Node.js обновлён.",
    ] {
        let issues = checker
            .check_with_options(input, &strict_options())
            .unwrap()
            .into_issues();
        assert!(
            issues.iter().all(|i| i.rule_id != rule),
            "{input}: {issues:?}"
        );
    }
}

#[test]
fn resultative_adverb_does_not_split_coordinating_conjunction() {
    let checker = checker();
    let rule = "ru.punctuation.comma_before_resultative_connector_basic";
    for input in [
        "Сервис слушает 127.0.0.1:8080 и поэтому недоступен напрямую.",
        "Сервис перегрелся и поэтому остановился.",
        "Сервис не отвечает и поэтому работает через fallback.",
        "API не отвечает и поэтому сервис работает через fallback.",
        "Поезд задержался, и поэтому пассажиры опоздали.",
        "Поезд задержался и поэтому пассажиры опоздали.",
        "Он не пришёл, а поэтому встреча не состоялась.",
        "Он устал, но поэтому не стал работать.",
        "Сервис перегрелся и\tпоэтому остановился.",
    ] {
        let issues = checker
            .check_with_options(input, &strict_options())
            .unwrap()
            .into_issues();
        assert!(
            issues.iter().all(|issue| issue.rule_id != rule),
            "{input}: {issues:?}"
        );
    }
    let independent = "API не отвечает и поэтому сервис работает через fallback.";
    let issues = checker
        .check_with_options(independent, &strict_options())
        .unwrap()
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.punctuation.comma_between_compound_sentence_parts")
        .expect("independent clauses");
    assert_eq!(
        format!(
            "{}{}{}",
            &independent[..issue.span.start],
            issue.replacement.as_deref().unwrap(),
            &independent[issue.span.end..]
        ),
        "API не отвечает, и поэтому сервис работает через fallback."
    );
    let input = "API не отвечает поэтому сервис работает через fallback.";
    let issues = checker
        .check_with_options(input, &strict_options())
        .unwrap()
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == rule)
        .expect("bare resultative boundary");
    assert_eq!(
        format!(
            "{}{}{}",
            &input[..issue.span.start],
            issue.replacement.as_deref().unwrap(),
            &input[issue.span.end..]
        ),
        "API не отвечает, поэтому сервис работает через fallback."
    );
}
