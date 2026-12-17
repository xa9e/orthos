//! ORTHOS_TEST_PRODUCTION_CACHE=... cargo test --test chat_relative_review -- --include-ignored
use orthos::{
    CheckOptions, Checker, Corpus, DiagnosticProofKind, ExecutionStrategy, MorphAnalyzer, Profile,
    RuleId, StatusFilter, apply_editor_issue_replacements, apply_verified_issue_replacements,
    morph::IndexedMorphAnalyzer, retain_postcondition_safe_fix_closure,
};

const ID: &str = "ru.grammar.relative_pronoun_case_role_basic";

fn chat() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Chat;
    options
}

fn production(supplement: bool) -> Checker {
    let path = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full cache path");
    let morph = IndexedMorphAnalyzer::open(path, supplement, 1).unwrap();
    assert!(morph.has_large_opencorpora());
    Checker::with_morph_analyzer(Corpus::load_embedded().unwrap(), morph).with_rule_worker_limit(2)
}

#[test]
fn explicit_chat_filters_never_leak_document_repairs_or_enable_the_fixture() {
    let checker = Checker::new(Corpus::load_embedded().unwrap());
    let text = "Система, которой использует оператор, готова.";
    let mut options = chat();
    assert!(checker.selected_rules(&options).any(|rule| rule.id == ID));
    for mode in 0..3 {
        if mode == 1 {
            options
                .rule_filter
                .include_rule_ids
                .insert(RuleId::new(ID).unwrap());
        } else if mode == 2 {
            options.rule_filter.include_rule_ids.clear();
            options
                .rule_filter
                .statuses
                .insert(StatusFilter::Implemented);
        }
        let checked = checker.check_with_options(text, &options).unwrap();
        assert!(!checked.issues().iter().any(|i| i.rule_id == ID));
    }
    options.rule_filter.profile = Profile::Strict;
    assert!(
        checker
            .check_with_options(text, &options)
            .unwrap()
            .issues()
            .iter()
            .any(|i| i.rule_id == ID && !i.proof.as_ref().unwrap().is_review_only())
    );
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn independent_case_and_agreement_evidence_authorize_only_one_tap() {
    for supplement in [false, true] {
        let checker = production(supplement);
        let options = chat();
        let check = |s: &str| checker.check_with_options(s, &options);
        for (text, observed, expected) in [
            ("Это завод, который руководит сестра.", "который", "которым"),
            (
                "Это отдел, который заведует наш сосед.",
                "который",
                "которым",
            ),
            ("Это проект, которому мы гордимся.", "которому", "которым"),
            ("Это спортсмен, которого я помогаю.", "которого", "которому"),
            ("Это дочь, которому мы доверяем.", "которому", "которой"),
            (
                "😅 Это вопрос, к которого я вернусь.",
                "которого",
                "которому",
            ),
            ("Я вижу лес, из которым бежит заяц.", "которым", "которого"),
            ("Это задача, о который мы говорили.", "который", "которой"),
            (
                "Схема, по которую мы ориентируемся, устарела.",
                "которую",
                "которой",
            ),
            ("Это башня, который обрушилась.", "который", "которая"),
            (
                "Мы нашли открытки, автора которого давно искали.",
                "которого",
                "которых",
            ),
            (
                "Это документ, копии которую отправлены в архив.",
                "которую",
                "которого",
            ),
            (
                "Мы нашли архив, доступ к которого закрыли.",
                "которого",
                "которому",
            ),
            (
                "Привезли открытки, который мы заказали.",
                "который",
                "которые",
            ),
            (
                "Они выбрали форму, который мы предложили.",
                "который",
                "которую",
            ),
            (
                "Это люди, с которых мы ходили в поход.",
                "которых",
                "которыми",
            ),
            ("Это сотрудник, который мы видели.", "который", "которого"),
        ] {
            let checked = check(text).unwrap();
            let [issue] = checked.issues() else {
                panic!("{text}: {:?}", checked.issues())
            };
            assert_eq!(issue.rule_id, ID);
            assert_eq!(&text[issue.span.start..issue.span.end], observed);
            assert_eq!(issue.replacement.as_deref(), Some(expected), "{text}");
            let proof = issue.proof.as_ref().unwrap();
            assert_eq!(proof.kind(), DiagnosticProofKind::GovernmentConflict);
            assert!(proof.is_review_only() && !proof.is_actionable());
            for key in [
                "antecedent",
                "relative_predicate",
                "relative_expected_case",
                "relative_role",
            ] {
                assert!(
                    proof
                        .facts()
                        .iter()
                        .any(|fact| fact.key == key && fact.span.is_some())
                );
            }
            assert_eq!(
                apply_verified_issue_replacements(text, checked.checked_issues()).text(),
                text
            );
            let editor = apply_editor_issue_replacements(text, checked.checked_issues());
            let safe =
                retain_postcondition_safe_fix_closure(text, &checked, editor, check).unwrap();
            assert_eq!(safe.text(), text.replacen(observed, expected, 1), "{text}");
            assert_eq!((safe.stage_count(), safe.applied_count()), (1, 1));
            assert!(
                check(safe.text()).unwrap().issues().is_empty(),
                "{}",
                safe.text()
            );
            let mut parallel = options.clone();
            parallel.execution_strategy = ExecutionStrategy::DeterministicParallel;
            assert_eq!(
                checked.issues(),
                checker
                    .check_with_options(text, &parallel)
                    .unwrap()
                    .issues()
            );
        }
    }
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn abstain_on_competition_partitives_unproved_subjects_and_boundaries() {
    for supplement in [false, true] {
        let checker = production(supplement);
        for text in [
            "Книга автора, который написал роман.",
            "Мы нашли письмо врача, с которым я говорил.",
            "Это мнение учителя, которое я слышал.",
            "Проект и программа, которые мы предложили.",
            "Это горы, с которых мы ходили к морю.",
            "Это завод, на который мы работаем.",
            "Вот год, с которого мы работаем дистанционно.",
            "Это время, в которое мы жили.",
            "Это сумма, на которую мы жили.",
            "Это ночь, на которую мы остаёмся в отеле.",
            "Это сеанс, на который остаётся всего один билет.",
            "Это месяц, с которого они дружат.",
            "Это год, с которого мы разговариваем по телефону.",
            "Я добавил соли, которую мы привезли.",
            "Мы купили рыбы, которую мы пожарили.",
            "Это книга, которую я помог купить.",
            "Это проект, который мы помогли закончить.",
            "Это человек, который помог сестре.",
            "Это студенты, которые читают книги.",
            "Это остров, на который мы высадились.",
            "Это проект, который мы не проверили.",
            "Это проект, который управляет.",
            "Это проект, которому мы в школе гордимся.",
            "Это проект, которому\nмы гордимся.",
            "Это проект, которому мы. Гордимся победой.",
            "Это проект, которому в городе управляет команда.",
            "Это проект, которому мы #гордимся.",
            "Это @проект, которому мы гордимся.",
            "Это проект, которому мы гордимся.txt",
            "Пример: «Это проект, которому мы гордимся.»",
            "`Это проект, которому мы гордимся.`",
        ] {
            let result = checker.check_with_options(text, &chat()).unwrap();
            assert!(
                !result.issues().iter().any(|i| i.rule_id == ID),
                "{text}: {:?}",
                result.issues()
            );
        }
    }
}
