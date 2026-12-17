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
            // A subject need not be the final two words of a sentence.
            ("Это река, который впадает в озеро.", "который", "которая"),
            (
                "Музей, которая открылся вчера, привлекает туристов.",
                "которая",
                "который",
            ),
            ("Это ученики, которая приехали вчера.", "которая", "которые"),
            (
                "Мы заметили скалу, который возвышалась над морем.",
                "который",
                "которая",
            ),
            (
                "Станция, который расположена на северной окраине, пока закрыта.",
                "который",
                "которая",
            ),
            (
                "Это здание, которая построено в сентябре.",
                "которая",
                "которое",
            ),
            (
                "Это документы, которая были отправлены в архив.",
                "которая",
                "которые",
            ),
            (
                "Решение, которая было принято в сентябре, обсуждали вчера.",
                "которая",
                "которое",
            ),
            (
                "Это компания, который вчера подготовила новую заявку.",
                "который",
                "которая",
            ),
            (
                "Это дети, которая покупают газету в киоске.",
                "которая",
                "которые",
            ),
            (
                "Это экспедиция, который недавно вернулась из похода.",
                "который",
                "которая",
            ),
            (
                "Когда стемнело, мы заметили башню, который рухнула ночью, и сразу позвонили спасателям.",
                "который",
                "которая",
            ),
            (
                "Когда закончился концерт и в зале погас свет, мы заметили женщину, который недавно вернулась из экспедиции, и сразу же вспомнили её рассказ.",
                "который",
                "которая",
            ),
            (
                "Прежде чем отправить отчёт в редакцию, мы проверили заявку, который появилась на сайте, и убедились в том, что она уже одобрена.",
                "который",
                "которая",
            ),
            // A preverbal matrix noun isn't a second member of the NP.
            (
                "Когда стало темно, турист заметил высокую башню, который возвышалась над лесом, и достал камеру.",
                "который",
                "которая",
            ),
            (
                "По завершении работ комиссия проверила новую станцию, который была построена в сентябре, и открыла движение.",
                "который",
                "которая",
            ),
            // A second finite subject plus the transitive frame proves
            // object case. Adjuncts belong to the same editor proof.
            (
                "Редактор открыл новую статью, который мы вчера подготовили для журнала.",
                "который",
                "которую",
            ),
            (
                "Пока в зале продолжался спор, журналист обнаружил интересные страницы, которая мы читали на прошлой неделе, и вернулся к микрофону.",
                "которая",
                "которые",
            ),
            (
                "Когда кончился дождь, сосед нашёл старую фотографию, который я оставил на полке, и отдал её мне.",
                "который",
                "которую",
            ),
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
            "Это врач, которая работает в больнице.",
            "Мы встретили инженера, которая работает на заводе.",
            "Это дочь учителя, которая работает в школе.",
            "Я заметил мальчика и девочку, которые сидели на мосту.",
            "Я заметил мальчика, девочку, которые сидели на мосту.",
            "Это система, который поддерживает модуль.",
            "Это бригада, который работаем в городе.",
            "Это бригада, который работают в городе.",
            "Это улица, который обрушилась ночью крыша.",
            "Это проект, который завершает проверку команда.",
            "Это компания, который подготовила новый заявку.",
            "Это компания, который подготовила заявку и ушла.",
            "Это проект, которая были подписаны в октябре.",
            "Это письмо, который было отправлена в пятницу.",
            "Это дом, который был построена в прошлом году.",
            "Это схема, который предложено ввести.",
            "Это башня, который рухнула в #городе.",
            "Это башня, который рухнула в городе.txt",
            "Это река, который впадает в\nозеро.",
            "Это река, который впадает в.",
            "Это река, который впадает в озеро сегодня утром вечером дома потом снова в пятницу.",
            "Пример: «Это башня, который рухнула ночью.»",
            "`Это башня, который рухнула ночью.`",
            "Это проект, которому мы в школе гордимся.",
            "Это проект, которому\nмы гордимся.",
            "Это проект, которому мы. Гордимся победой.",
            "Это проект, которому в городе управляет команда.",
            "Это проект, которому мы #гордимся.",
            "Это @проект, которому мы гордимся.",
            "Это проект, которому мы гордимся.txt",
            "Пример: «Это проект, которому мы гордимся.»",
            "`Это проект, которому мы гордимся.`",
            "Осенью ребёнок нашёл книгу учителя, который работал в деревне.",
            "Директор утвердил программу и смету, которые мы составили в отделе.",
            "Когда наступила ночь, турист заметил башню, которую мы помогли ему найти.",
            "Пока он работал, сосед купил рыбы, которую мы пожарили вчера.",
            "Редактор открыл новую статью, который мы вчера попросили автора проверить.",
            "Редактор открыл новую статью, который мы вчера подготовили для.",
            "Редактор открыл новую статью, который мы вчера подготовили и отправили.",
            "Редактор открыл новую статью, который мы вчера подготовили для #журнала.",
            "Редактор открыл новую статью который мы вчера подготовили для журнала.",
            "Редактор открыл новую статью, который мы вчера подготовили для журнала.txt",
            "Редактор открыл новую статью, который мы вчера подготовили для\nжурнала.",
            "Это причина, которую я помог, по его просьбе, установить.",
            "Это терапевт, которая выписывает справку.",
            "Кто-то из участников, которому ты помог, позвонил.",
            "Одна из статей, которую мы проверили вчера, опубликована.",
            "Это лучший среди специалистов, к которому я обратился.",
            "Мы с братом, которых он видел, уже дома.",
            "Мы с дочерью, которым ты помог, едем домой.",
            "Это книга, которую я помог в прошлом учебном году издать.",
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

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn compound_relative_proof_seals_only_the_local_clause_and_never_a_bulk_edit() {
    let checker = production(false);
    let text = "😅 Когда стемнело, мы заметили башню, который была построена в сентябре, и сразу узнали её.";
    let checked = checker.check_with_options(text, &chat()).unwrap();
    let [issue] = checked.issues() else {
        panic!("{:?}", checked.issues())
    };
    assert_eq!(issue.rule_id, ID);
    let proof = issue.proof.as_ref().unwrap();
    assert!(proof.is_review_only() && !proof.is_actionable());
    let facts = proof.facts();
    for (key, word) in [
        ("antecedent", "башню"),
        ("relative_auxiliary", "была"),
        ("relative_predicate", "построена"),
        ("relative_clause_tail", "сентябре"),
        (
            "edit_policy",
            "мы заметили башню, который была построена в сентябре",
        ),
    ] {
        let span = facts.iter().find(|f| f.key == key).unwrap().span.unwrap();
        assert_eq!(&text[span.start..span.end], word);
    }
    assert_eq!(
        apply_verified_issue_replacements(text, checked.checked_issues()).text(),
        text
    );
    let edit = apply_editor_issue_replacements(text, checked.checked_issues());
    assert_eq!(edit.text(), text.replace("который", "которая"));
    let altered = text.replace("сентябре", "декабре");
    assert_eq!(
        apply_editor_issue_replacements(&altered, checked.checked_issues()).text(),
        altered
    );
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn review_scope_includes_the_proved_object_tail() {
    let checker = production(true);
    let text = "Редактор открыл новую статью, который мы вчера подготовили для журнала.";
    let checked = checker.check_with_options(text, &chat()).unwrap();
    let [issue] = checked.issues() else {
        panic!("{:?}", checked.issues())
    };
    let proof = issue.proof.as_ref().unwrap();
    for (key, value) in [
        ("relative_subject", "мы"),
        ("relative_clause_tail", "журнала"),
        ("edit_policy", text.trim_end_matches('.')),
    ] {
        let span = proof
            .facts()
            .iter()
            .find(|f| f.key == key)
            .unwrap()
            .span
            .unwrap();
        assert_eq!(&text[span.start..span.end], value);
    }
    let changed = text.replace("журнала", "вечера");
    assert_eq!(
        apply_editor_issue_replacements(&changed, checked.checked_issues()).text(),
        changed
    );
}
