//! ORTHOS_TEST_PRODUCTION_CACHE=... cargo test --test function_word_review -- --include-ignored
use orthos::{
    CheckOptions, Checker, Corpus, DiagnosticProofKind, MorphAnalyzer, Profile, RuleId,
    StatusFilter, apply_editor_issue_replacements, apply_verified_issue_replacements,
    morph::IndexedMorphAnalyzer, retain_postcondition_safe_fix_closure,
};

const RULE: &str = "ru.orthography.cyrillic_lexicon_typo_basic";
const CASES: &[(&str, &str, &str)] = &[
    (
        "🙂 В течении рабочей недели шёл дождь.",
        "В течении",
        "В течение",
    ),
    (
        "Ждали в течении трёх долгих месяцев.",
        "в течении",
        "в течение",
    ),
    ("Позвони в течении 15 минут.", "в течении", "в течение"),
    (
        "Ответим в течении 21 рабочего дня.",
        "в течении",
        "в течение",
    ),
    ("Позвони в течении получаса.", "в течении", "в течение"),
    (
        "В продолжении всей зимы было холодно.",
        "В продолжении",
        "В продолжение",
    ),
    ("В течение ручья виднелись камни.", "В течение", "В течении"),
    (
        "Водоворот появился в течение горной реки.",
        "в течение",
        "в течении",
    ),
    (
        "В следствии снегопада поезда задержались.",
        "В следствии",
        "Вследствие",
    ),
    (
        "Занятия отменили в следствии сильного мороза.",
        "в следствии",
        "вследствие",
    ),
    ("Мы поговорили на счёт аренды.", "на счёт", "насчёт"),
    ("Спроси на счет летней поездки.", "на счет", "насчёт"),
    ("Я выберу тоже, что и ты.", "тоже", "то же"),
    ("Они заказали тоже, что и вчера.", "тоже", "то же"),
    ("Она вернулась, что бы помочь.", "что бы", "чтобы"),
    ("Закрой окно, что бы не простудиться.", "что бы", "чтобы"),
    (
        "Я взял тёплую куртку, что бы не замёрзнуть.",
        "что бы",
        "чтобы",
    ),
];

fn chat() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Chat;
    options
}

fn production(supplement: bool) -> Checker {
    let path = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full cache path");
    let model = IndexedMorphAnalyzer::open(path, supplement, 1).unwrap();
    assert!(model.has_large_opencorpora());
    Checker::with_morph_analyzer(Corpus::load_embedded().unwrap(), model)
}

#[test]
fn demo_cannot_establish_a_function_word_interpretation() {
    let checker = Checker::new(Corpus::load_embedded().unwrap());
    for &(text, _, _) in CASES {
        let result = checker.check_with_options(text, &chat()).unwrap();
        assert!(
            result.issues().iter().all(|i| i.rule_id != RULE),
            "{text}: {:?}",
            result.issues()
        );
    }
}

#[test]
#[ignore = "set ORTHOS_TEST_PRODUCTION_CACHE"]
fn dictionary_contrasts_are_one_manual_edit_even_with_explicit_rule_selection() {
    for supplement in [false, true] {
        let checker = production(supplement);
        let mut strict = chat();
        strict.rule_filter.profile = Profile::Strict;
        let mut isolated = chat();
        isolated
            .rule_filter
            .include_rule_ids
            .insert(RuleId::new(RULE).unwrap());
        let mut by_status = chat();
        by_status
            .rule_filter
            .statuses
            .insert(StatusFilter::Implemented);
        for options in [chat(), strict, isolated, by_status] {
            let check = |s: &str| checker.check_with_options(s, &options);
            for &(text, source, expected) in CASES {
                let checked = check(text).unwrap();
                let [issue] = checked.issues() else {
                    panic!("{:?} {text}: {:?}", options.rule_filter, checked.issues());
                };
                assert_eq!(issue.rule_id, RULE, "{text}");
                assert_eq!(&text[issue.span.start..issue.span.end], source);
                assert_eq!(issue.replacement.as_deref(), Some(expected), "{text}");
                let proof = issue.proof.as_ref().unwrap();
                assert_eq!(proof.kind(), DiagnosticProofKind::LexicalConflict);
                assert!(proof.is_review_only() && !proof.is_actionable());
                assert_eq!(proof.conflict().unwrap().kind, "function_word_contrast");
                assert_eq!(
                    apply_verified_issue_replacements(text, checked.checked_issues()).text(),
                    text
                );
                let editor = apply_editor_issue_replacements(text, checked.checked_issues());
                let safe =
                    retain_postcondition_safe_fix_closure(text, &checked, editor, check).unwrap();
                assert_eq!((safe.stage_count(), safe.applied_count()), (1, 1), "{text}");
                assert_eq!(safe.text(), text.replacen(source, expected, 1), "{text}");
                assert!(
                    check(safe.text()).unwrap().issues().is_empty(),
                    "{}",
                    safe.text()
                );
                assert!(
                    apply_editor_issue_replacements(&format!("{text}!"), checked.checked_issues())
                        .applied()
                        .is_empty()
                );
            }
        }
    }
}

#[test]
#[ignore = "set ORTHOS_TEST_PRODUCTION_CACHE"]
fn ambiguous_or_protected_readings_do_not_license_a_rewrite() {
    let checker = production(true);
    let mut options = chat();
    options
        .rule_filter
        .include_rule_ids
        .insert(RuleId::new(RULE).unwrap());
    for text in [
        "Мы вмешались в течение реки.",
        "Изменения в течение реки внесли строители.",
        "В течение реки попали посторонние предметы.",
        "В течении болезни наступил перелом.",
        "В продолжении рассказа нам встретился старый знакомый.",
        "В течении недельной поездки.",
        "Нас интересовали подробности в следствии по делу.",
        "Он участвовал в следствии аварии.",
        "В следствии поломки появились новые улики.",
        "Он перевёл деньги на счёт клиента.",
        "Поставили на счёт матча.",
        "Мы договорились на счёт банка.",
        "Нужно поговорить на счёт.",
        "Я думаю тоже, что и он придёт.",
        "Я хочу тоже.",
        "Она тоже, что и говорить, устала.",
        "Скажи, что бы сделать.",
        "Не знаю, что бы не забыть.",
        "Что бы мне купить?",
        "Что бы ни случилось, звони.",
        "Надо успеть во что бы то ни стало.",
        "В течении другой месяца.",
        "В течении 10 часа.",
        "В течении 11 дня.",
        "В течении 21 дней.",
        "В течении 5-7 дней.",
        "В течении 1.5 часа.",
        "В течении 2трёх дней.",
        "В течении 2 трёх дней.",
        "В течении 3\nдней.",
        "Я читал тоже, что и он уехал.",
        "В течении\nнедели.",
        "В течении, недели.",
        "поговорили. На счёт аренды.",
        "Я вернулся: что бы помочь.",
        "Вернулся, что бы\nпомочь.",
        "Слово «в течении года»",
        "Фраза: «мы поговорили на счёт аренды»",
        "`поговорили на счёт аренды`",
        "#поговорили на счёт аренды",
        "В течении месяца_отчёта.",
        "В течении недели.данные",
        "В течении недели()",
        "В течении НЕДЕЛИ.",
    ] {
        let checked = checker.check_with_options(text, &options).unwrap();
        assert!(
            checked.issues().is_empty(),
            "{text}: {:?}",
            checked.issues()
        );
    }
}
