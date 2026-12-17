//! ORTHOS_TEST_PRODUCTION_CACHE=... cargo test --test chat_valency_review -- --include-ignored
use orthos::{
    CheckOptions, Checker, Corpus, DiagnosticProofKind, ExecutionStrategy, MorphAnalyzer, Profile,
    apply_editor_issue_replacements, apply_verified_issue_replacements,
    morph::IndexedMorphAnalyzer, retain_postcondition_safe_fix_closure,
};

const VERB: &str = "ru.grammar.verb_government_basic";
const NOUN: &str = "ru.grammar.noun_government_expanded";

fn options(profile: Profile) -> CheckOptions {
    let mut o = CheckOptions::default();
    o.rule_filter.profile = profile;
    o
}

fn production(supplement: bool) -> Checker {
    let path = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full cache path");
    let morph = IndexedMorphAnalyzer::open(path, supplement, 1).unwrap();
    assert!(morph.has_large_opencorpora());
    Checker::with_morph_analyzer(Corpus::load_embedded().unwrap(), morph).with_rule_worker_limit(2)
}

#[test]
fn no_reviewed_valency_from_demo_or_document_only_frames() {
    let checker = Checker::new(Corpus::load_embedded().unwrap());
    for text in [
        "Он управляет проект.",
        "Мы обсудили о поездке.",
        "Оплата за парковку.",
        "Доступ к проектом.",
    ] {
        let result = checker
            .check_with_options(text, &options(Profile::Chat))
            .unwrap();
        assert!(
            result
                .issues()
                .iter()
                .all(|i| i.rule_id != VERB && i.rule_id != NOUN),
            "{text}"
        );
    }
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn governed_constituent_is_one_reviewed_edit_and_never_an_automatic_one() {
    for supplement in [false, true] {
        let checker = production(supplement);
        for profile in [Profile::Chat, Profile::Strict] {
            let options = options(profile);
            let check = |s: &str| checker.check_with_options(s, &options);
            for (text, expected_rule, source, target) in [
                (
                    "Они оплатили за телефонную связь.",
                    VERB,
                    "за телефонную связь",
                    "телефонную связь",
                ),
                (
                    "Оплата за коммунальные услуги.",
                    NOUN,
                    "за коммунальные услуги",
                    "коммунальных услуг",
                ),
                (
                    "Потребуется оплата за проживание.",
                    NOUN,
                    "за проживание",
                    "проживания",
                ),
                (
                    "Они уделяли особое внимание к деталям.",
                    VERB,
                    "к деталям",
                    "деталям",
                ),
                (
                    "Мы уделяли много внимания к качеству.",
                    VERB,
                    "к качеству",
                    "качеству",
                ),
                (
                    "Переводчик сослался об отчёте.",
                    VERB,
                    "об отчёте",
                    "на отчёт",
                ),
                (
                    "Он сослался о новом законе.",
                    VERB,
                    "о новом законе",
                    "на новый закон",
                ),
                (
                    "Мы обсуждали о новых проектах.",
                    VERB,
                    "о новых проектах",
                    "новые проекты",
                ),
                (
                    "Опишите о событиях прошлого года.",
                    VERB,
                    "о событиях",
                    "события",
                ),
                (
                    "Он предупредил нас за аварию.",
                    VERB,
                    "за аварию",
                    "об аварии",
                ),
                (
                    "Директор предупредил сотрудников за задержку.",
                    VERB,
                    "за задержку",
                    "о задержке",
                ),
                (
                    "Это поможет разобраться эти правила.",
                    VERB,
                    "эти правила",
                    "в этих правилах",
                ),
                (
                    "Помоги разобраться эту проблему.",
                    VERB,
                    "эту проблему",
                    "в этой проблеме",
                ),
                (
                    "Сестра заведует новую мастерскую.",
                    VERB,
                    "новую мастерскую",
                    "новой мастерской",
                ),
                ("Он заведует библиотеку.", VERB, "библиотеку", "библиотекой"),
                // In document mode these already have case-government diagnostics.
                (
                    "Он гордится свою работу.",
                    VERB,
                    "свою работу",
                    "своей работой",
                ),
                (
                    "Врач руководит поликлинику.",
                    VERB,
                    "поликлинику",
                    "поликлиникой",
                ),
            ] {
                if profile != Profile::Chat
                    && (text.contains("гордится") || text.contains("руководит"))
                {
                    continue;
                }
                let checked = check(text).unwrap();
                let [issue] = checked.issues() else {
                    panic!("{profile:?} {text}: {:?}", checked.issues())
                };
                assert_eq!(issue.rule_id, expected_rule, "{text}");
                assert_eq!(&text[issue.span.start..issue.span.end], source);
                assert_eq!(issue.replacement.as_deref(), Some(target), "{text}");
                let proof = issue.proof.as_ref().unwrap();
                assert_eq!(proof.kind(), DiagnosticProofKind::GovernmentConflict);
                assert!(proof.is_review_only() && !proof.is_actionable());
                for key in [
                    "opencorpora_lemma_id",
                    "opencorpora_paradigm_id",
                    "model_lemma",
                    "model_source_id",
                ] {
                    assert!(
                        proof
                            .facts()
                            .iter()
                            .any(|fact| fact.key == key && !fact.value.is_empty())
                    );
                }
                assert_eq!(
                    apply_verified_issue_replacements(text, checked.checked_issues()).text(),
                    text
                );
                let editor = apply_editor_issue_replacements(text, checked.checked_issues());
                let safe =
                    retain_postcondition_safe_fix_closure(text, &checked, editor, check).unwrap();
                assert_eq!(
                    safe.text(),
                    text.replacen(source, target, 1),
                    "{profile:?} {text}"
                );
                assert_eq!((safe.stage_count(), safe.applied_count()), (1, 1));
                assert!(
                    check(safe.text()).unwrap().issues().is_empty(),
                    "{}",
                    safe.text()
                );
                let stale = format!("{text}!");
                assert!(
                    apply_editor_issue_replacements(&stale, checked.checked_issues())
                        .applied()
                        .is_empty()
                );
            }
        }
    }
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn no_proposal_for_beneficiaries_time_clauses_coordination_or_mentions() {
    for supplement in [false, true] {
        let checker = production(supplement);
        for text in [
            "Он оплатил за друга билеты.",
            "Я оплачу за тебя.",
            "Мы оплатили за час до отправления.",
            "Они оплатили за свой счёт.",
            "Оплата за месяц.",
            "Плата за проезд.",
            "Он заплатил за поездку.",
            "Мы произвели оплату услуг.",
            "Меня предупредили за неделю до встречи.",
            "Он предупредил меня за час.",
            "Задание к вечеру.",
            "Она уделила внимание к вечеру.",
            "Удели внимание к сроку.",
            "Удели внимание к завтраку.",
            "Удели внимание к обеду.",
            "Удели внимание к ужину.",
            "Мы уделили внимание к выходным.",
            "Он проявил внимание к деталям.",
            "Обратите внимание на вопрос.",
            "Мы говорили о поездке.",
            "Он сослался на новый закон.",
            "Она разбирается в вопросе.",
            "Он гордится своей работой.",
            "Она руководила целую вахту.",
            "Мы пользовались всю дорогу.",
            "Он любовался всю ночь.",
            "Они управляли одну смену.",
            "Тут разобрался вопрос о переносе.",
            "Мы описали о событиях и встречах.",
            "Он сослался о планах, решениях и прогнозах.",
            "Он сослался о новой законе.",
            "Учимся разобраться эту вопрос.",
            "Сестра заведует отдел.",
            "Он описал о неизвестноечто.",
            "Пример: «обсудить о поездке».",
            "Оплатить\nза связь.",
            "Сослался о\u{2028}решении.",
            "`оплатить за связь`",
            "Он обсудил о проекте.рф",
            "@сослался о плане.",
            "Оплата за связь:ключ",
            "Доступ к проектом.",
            "Жду ответу.",
            "Мы хотим разобраться с задачей.",
        ] {
            let checked = checker
                .check_with_options(text, &options(Profile::Chat))
                .unwrap();
            assert!(
                checked
                    .issues()
                    .iter()
                    .all(|i| i.rule_id != VERB && i.rule_id != NOUN),
                "{text}: {:?}",
                checked.issues()
            );
        }
    }
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn trusted_exact_payment_rules_win_and_parallel_check_is_identical() {
    let checker = production(true);
    let mut parallel = options(Profile::Chat);
    parallel.execution_strategy = ExecutionStrategy::DeterministicParallel;
    for text in [
        "Оплатить за проезд.",
        "Нужно оплатить за обучение.",
        "😃 оплатили за связь",
        "Обсудили о поездке.",
    ] {
        let serial = checker
            .check_with_options(text, &options(Profile::Chat))
            .unwrap();
        let concurrent = checker.check_with_options(text, &parallel).unwrap();
        assert_eq!(serial.issues().len(), 1, "{text}: {:?}", serial.issues());
        let a = &serial.issues()[0];
        let [b] = concurrent.issues() else {
            panic!("{text}")
        };
        assert_eq!(
            (&a.rule_id, a.span, &a.replacement),
            (&b.rule_id, b.span, &b.replacement)
        );
        if text.contains("проезд") || text.contains("обучение") {
            assert_ne!(a.rule_id, VERB);
        }
    }
}
