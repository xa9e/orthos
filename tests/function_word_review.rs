//! ORTHOS_TEST_PRODUCTION_CACHE=... cargo test --test function_word_review -- --include-ignored
use orthos::{
    CheckOptions, Checker, Corpus, DiagnosticProofKind, MorphAnalyzer, Profile, RuleId,
    StatusFilter, apply_editor_issue_replacements, apply_verified_issue_replacements,
    morph::IndexedMorphAnalyzer, retain_postcondition_safe_fix_closure,
};

const RULE: &str = "ru.orthography.cyrillic_lexicon_typo_basic";
const CASES: &[(&str, &str, &str)] = &[
    ("Что бы успеть на поезд, выходи заранее.", "Что бы", "Чтобы"),
    ("Что бы не опоздать, нужно выйти сейчас.", "Что бы", "Чтобы"),
    (
        "Я посмотрел расписание. Что бы доехать до станции, мы сели на автобус.",
        "Что бы",
        "Чтобы",
    ),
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
    ("Я хочу, что бы ты пришёл.", "что бы", "чтобы"),
    ("🙂 Я хотела, что бы ты мне ответил.", "что бы", "чтобы"),
    ("Мы попросили, что бы дети не шумели.", "что бы", "чтобы"),
    ("Хотелось бы, что бы они успели.", "что бы", "чтобы"),
    ("Вам нужно, что бы мы пришли?", "что бы", "чтобы"),
    ("Я не хочу, что бы ты завтра опоздала.", "что бы", "чтобы"),
    ("Она потребовала, что бы я ушёл.", "что бы", "чтобы"),
    ("Он добился, что бы поезд остановился.", "что бы", "чтобы"),
    ("Чтобы ты ни выбрал, я тебя поддержу.", "Чтобы", "Что бы"),
    ("Чтобы ни случилось, звони.", "Чтобы", "Что бы"),
    (
        "Чтобы мы ни делали, он всегда был недоволен.",
        "Чтобы",
        "Что бы",
    ),
    (
        "Я сделаю всё для того, что бы тебе помочь.",
        "что бы",
        "чтобы",
    ),
    (
        "Для того что бы не опоздать, выйди раньше.",
        "что бы",
        "чтобы",
    ),
    ("Вместо того что бы спорить, послушай.", "что бы", "чтобы"),
    (
        "Для того, что бы мы успели, он заказал такси.",
        "что бы",
        "чтобы",
    ),
    ("Я взял ручку, что бы записать адрес.", "что бы", "чтобы"),
    ("Он сделал паузу, что бы отдышаться.", "что бы", "чтобы"),
    ("Я хочу, что бы все успели.", "что бы", "чтобы"),
    (
        "Он попросил, что бы это осталось между нами.",
        "что бы",
        "чтобы",
    ),
    (
        "Я поддержу тебя, чтобы ты ни выбрал, и не передумаю.",
        "чтобы",
        "что бы",
    ),
    ("Чтобы ни говорили, я останусь.", "Чтобы", "Что бы"),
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
        "Что бы почитать, пока мы ждём?",
        "Что бы мне купить, нужно решить заранее.",
        "Что бы такого сделать, я не знаю.",
        "Что бы успеть на поезд…",
        "Что бы успеть на поезд, выходить сейчас?",
        "Что бы успеть на поезд — выходи заранее.",
        "Что бы успеть на поезд, не знаю.",
        "Что бы успеть на поезд, выходи пораньше?..",
        "Что бы успеть на поезд, — гласила надпись.",
        "Чтобы успеть на поезд, выходи заранее.",
        "Чтобы не опоздать, нужно выйти сейчас.",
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
        "Не знаю, что бы ты выбрал.",
        "Что бы ты сделал на моём месте?",
        "Представь, что бы мы делали без него.",
        "Я хочу знать, что бы ты сказал.",
        "Мне важно, что бы ты сделал на его месте.",
        "Я хочу, что бы ты ни выбрал, помочь тебе.",
        "Мы попросили, что бы ни случилось, помочь нам.",
        "Не знаю, что бы ему посоветовать.",
        "Что бы ни произошло, я останусь.",
        "Взял то, что бы мне пригодилось.",
        "Взял то, что бы ты выбрал.",
        "Что бы купить, мы не решили.",
        "Что бы не забыть, я не знаю.",
        "Чтобы я ни разу не видел этого здесь!",
        "Мы хотим, чтобы он ни о чём не жалел.",
        "Чтобы ни одна лампа не горела!",
        "Хочу, чтобы он ни дня не пропустил.",
        "Чтобы ты не забыл, я напомню.",
        "Хочу, чтобы они не забыли.",
        "Фраза «Я хочу, что бы ты пришёл»",
        "Слово «Чтобы ни случилось»",
        "Я хочу, что бы вы пришёл.",
        "Я хочу, что бы он пришла.",
        "Чтобы ты ни пришёл, я уйду.",
        "Что бы нам с этим делать?",
        "Что бы купить, чтобы не ошибиться?",
        "Что бы ты ни сделал, всё равно приходи.",
        "Что бы ты ни сделал, я буду рядом.",
        "Попросили, что бы он ни ответил, не спорить.",
        "Нужно, что бы ни случилось, дождаться врача.",
        "Расскажи, что бы ты посоветовал.",
        "Я хочу, что бы сын помогли.",
        "Я хочу, что бы ты пришло.",
        "Я хочу, что бы ты придёшь.",
        "Я хочу, что бы ты ни выбрал, поддержать тебя.",
        "Я хочу, что бы\nты пришёл.",
        "Хотим, что, бы они успели.",
        "Что бы то ни было, продолжай.",
        "Чтобы он ни дня не пропустил!",
        "Чтобы ни ты, ни я не опоздали.",
        "Чтобы ничто не мешало, я выключил телефон.",
        "Чтобы он ни приходил, мы уйдём.",
        "Чтобы они ни сказал, я уйду.",
        "Я хочу: что бы ты пришёл.",
        "Я хочу. Что бы ты сделал?",
        "Я хотел бы узнать, что бы вы предпочли.",
        "Хочу, что бы вы ни выбрали, помочь.",
        "Я хочу, что бы ты пришёл.метод",
        "`хочу, что бы ты пришёл`",
        "#хочу, что бы ты пришёл",
        "Фраза «Чтобы ты ни выбрал, я тебя поддержу».",
        "Чтобы ты ни выбрал_метод, я помогу.",
        "Чтобы ты ни выбрал\nмы рядом.",
        "Для того что бы\nне опоздать, он вызвал такси.",
        "Для того. Что бы купить?",
        "Я купил другой прибор вместо того, что бы ты выбрал.",
        "Для того, что бы ты предложил, нам не хватит времени.",
        "Я сделал всё ради того, что бы ты назвал мелочью.",
        "Он записал вопрос, что бы ему купить.",
    ] {
        let checked = checker.check_with_options(text, &options).unwrap();
        assert!(
            checked.issues().is_empty(),
            "{text}: {:?}",
            checked.issues()
        );
    }
}

#[test]
#[ignore = "set ORTHOS_TEST_PRODUCTION_CACHE"]
fn initial_chat_purpose_preserves_lowercase_and_no_terminal_period() {
    let checker = production(true);
    let sentence = "что бы не опоздать, нужно выйти сейчас";
    let result = checker.check_with_options(sentence, &chat()).unwrap();
    let [issue] = result.issues() else {
        panic!("{:?}", result.issues());
    };
    assert_eq!(issue.rule_id, RULE);
    assert_eq!(issue.replacement.as_deref(), Some("чтобы"));
    assert_eq!(
        apply_verified_issue_replacements(sentence, result.checked_issues()).text(),
        sentence
    );
    let corrected = apply_editor_issue_replacements(sentence, result.checked_issues());
    assert_eq!(corrected.text(), "чтобы не опоздать, нужно выйти сейчас");
    assert!(
        checker
            .check_with_options(corrected.text(), &chat())
            .unwrap()
            .issues()
            .is_empty()
    );
}
