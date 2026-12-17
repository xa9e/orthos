//! ORTHOS_TEST_PRODUCTION_CACHE=/path/opencorpora.bincache \
//! cargo test --test cli_predicate_role_safety -- --ignored
use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};

const RULE: &str = "ru.grammar.subject_predicate_agreement_basic";

fn run(operation: &str, profile: &str, supplement: bool, input: &str) -> Vec<u8> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_orthos"));
    command
        .args([
            operation,
            "--no-config",
            "--profile",
            profile,
            "--require-production",
            "--require-indexes",
            "--morph-lexicon",
        ])
        .arg(std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full cache path"));
    if !supplement {
        command.arg("--no-curated-morph-supplement");
    }
    if operation == "fix" {
        command.args(["--format", "json", "--quiet"]);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

enum Expect {
    Clean,
    NotPredicate,
    Review,
    Suggest(&'static str),
    Replace(&'static str),
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn predicate_roles_survive_profile_and_dictionary_changes() {
    use Expect::*;
    let cases = [
        // A separate spelling rule may offer an infinitive here, but
        // agreement must not turn «Я начал учится» into «Я начал учусь».
        ("Я начал учится.", NotPredicate),
        ("Она начала стеснятся.", NotPredicate),
        ("Он начал стеснятся.", NotPredicate),
        ("Я начал боятся.", NotPredicate),
        ("Я рад готовится.", NotPredicate),
        ("Я уже начал регулярно учится.", NotPredicate),
        ("Ты начал готовится.", NotPredicate),
        ("Ты часто учится.", Replace("Ты часто учишься")),
        ("Она быстро учатся.", Replace("Она быстро учится")),
        ("Ты вряд ли учится.", Suggest("учишься")),
        // Free instrumental adjuncts do not occupy the valency slot
        // of the preceding adjective, verb or nominalization.
        ("Материалы доступны зимой.", Clean),
        ("Материалы доступны этой осенью.", Clean),
        ("Материалы доступны ранним утром.", Clean),
        ("Материалы доступны днём.", Clean),
        ("Материалы доступны ночью.", Clean),
        ("Я помогу вечером.", Clean),
        ("Мы ждём ранним утром.", Clean),
        ("Закончим проверку вечером.", Clean),
        ("Он известен своими книгами.", Clean),
        ("Город известен парками.", Clean),
        ("Актёр известен миру.", Clean),
        // Subject + object + transitive predicate, with a plain or
        // modified accusative. Do not make the object control agreement.
        ("Я письмо отправил вчера.", Clean),
        ("Я то письмо отправил вчера.", Clean),
        ("Я этот проект сдала.", Clean),
        ("Я то новое письмо отправил вчера.", Clean),
        ("Ты это место видел?", Clean),
        ("Он то место уже видел.", Clean),
        ("Она то задание выполнила.", Clean),
        ("Учитель это письмо прочитал.", Clean),
        ("Саша это место видел.", Clean),
        ("Я ничего не добавил.", Clean),
        ("Она ничего не подписала.", Clean),
        ("Ничего не заметили.", Clean),
        ("Археологи исследовали поселение готов.", Clean),
        ("Учёные исследовали оружие готов.", Clean),
        ("Они обнаружили старое поселение готов.", Clean),
        ("Выставка готов.", Replace("Выставка готова")),
        ("Он то письмо прочитало.", Replace("Он то письмо прочитал")),
        ("Она книгу написали.", Replace("Она книгу написала")),
        ("На столе письмо лежали.", Replace("письмо лежало")),
        ("Доступно изложенная теория помогает учиться.", Clean),
        ("Доступно объяснённая задача пригодилась.", Clean),
        (
            "Координатно ориентированная ось задаётся координатами.",
            Clean,
        ),
        ("Готово новая программа.", Replace("Готова новая программа")),
        (
            "Принято важная поправка.",
            Replace("Принята важная поправка"),
        ),
        ("Запах гари быстро исчез.", Clean),
        ("Дым печи быстро исчез.", Clean),
        ("Звук сирены резко оборвался.", Clean),
        ("Вид машины сильно изменился.", Clean),
        ("Глава семьи быстро вернулся.", Clean),
        ("Преодолеть сбой удалось быстро.", Clean),
        ("Преодолеть этот сбой не удалось.", Clean),
        ("Исписать весь блокнот оказалось легко.", Clean),
        ("Отчёт пришлось срочно переписать.", Clean),
        ("Обойти новый запрет не получилось.", Clean),
        ("Сбой не удалось преодолеть.", Clean),
        ("Трамвайный маршрут изменили утром.", Clean),
        ("Срок изменили вследствие задержки.", Clean),
        ("Сложный отчёт писали долго.", Clean),
        ("Письмо писали неделю.", Clean),
        ("Маршрут изменят утром.", Clean),
        ("МЧС вызвали.", Clean),
        ("ВУЗ открыли давно.", Clean),
        ("ВВП подсчитали.", Clean),
        ("НДС изменили.", Clean),
        // A prepositional noun cannot control the predicate.
        (
            "Из печи искры быстро исчез.",
            Replace("искры быстро исчезли"),
        ),
        (
            "На столе письма быстро исчез.",
            Replace("письма быстро исчезли"),
        ),
        // No local infinitive object, no impersonal reading.
        ("Эксперимент удалось.", Replace("Эксперимент удался")),
        (
            "Отчёт удалось. Проверить список можно.",
            Replace("Отчёт удался"),
        ),
        // Real subjects: nominative only, intransitive only, or an occupied object slot.
        ("Писатель писали книгу.", Replace("Писатель писал")),
        ("Я писали.", Review),
        ("Старый маршрут исчезли утром.", Replace("маршрут исчез")),
        ("Ураган изменили погоду.", Replace("Ураган изменил")),
        ("Уверенности не было ни в прогнозе, ни в расписании.", Clean),
        ("Надежды не будет.", Clean),
        ("Помощи не было.", Clean),
        ("Дороги не было видно.", Clean),
        ("Ты вряд ли успеешь на поезд.", Clean),
        ("Вы едва ли получите ответ.", Clean),
        ("Едва ли придёшь.", Clean),
        ("ВРЯД ЛИ БУДУ.", Clean),
        ("Ты куда пропал?", Clean),
        ("Вы это уже видели?", Clean),
        ("Ли пришёл.", Clean),
        ("На стене появились яркие пятна.", Clean),
        ("На стене появились яркие пятно от проектора.", Review),
        ("Вчера появились новые пятно.", Review),
        ("Маленькие дерево росли медленно.", Review),
        (
            "На стене появились яркое пятно.",
            Replace("появилось яркое пятно"),
        ),
        ("Ли буду на встрече.", Replace("Ли будет")),
        ("Вчера Ли буду на встрече.", Replace("Ли будет")),
        ("Ты вряд ли успеете вовремя.", Suggest("успеешь")),
        ("Мы навряд ли успеешь на поезд.", Suggest("успеем")),
        ("Новые встречи не было долгими.", Replace("встречи не были")),
        ("Встречи не было назначены.", Replace("Встречи не были")),
        ("Мы не было готовы.", Replace("Мы не были")),
        ("Серж не было очень богат.", Replace("Серж не был")),
        (
            "Старые газеты не будет лежать на столе.",
            Replace("газеты не будут"),
        ),
    ];
    let input = cases
        .iter()
        .map(|(text, _)| *text)
        .collect::<Vec<_>>()
        .join("\n");
    for profile in ["chat", "default", "strict"] {
        for supplement in [false, true] {
            let output = run("check-lines", profile, supplement, &input);
            let rows = std::str::from_utf8(&output).unwrap().lines();
            assert_eq!(rows.clone().count(), cases.len());
            for ((text, expected), row) in cases.iter().zip(rows) {
                let issues: Vec<Value> = serde_json::from_str(row).unwrap();
                let mut predicates = issues.iter().filter(|issue| issue["rule_id"] == RULE);
                let context = format!("{profile}, supplement={supplement}: {text}: {row}");
                match expected {
                    Clean => assert!(issues.is_empty(), "{context}"),
                    NotPredicate => assert!(
                        issues
                            .iter()
                            .all(|i| !i["rule_id"].as_str().unwrap().contains("subject_predicate")),
                        "{context}"
                    ),
                    Review => {
                        assert!(predicates.next().is_some(), "{context}");
                        assert!(
                            issues.iter().all(|i| i["replacement"].is_null()),
                            "{context}"
                        );
                    }
                    Suggest(replacement) => {
                        let issue = predicates.next().expect("missing modal predicate issue");
                        assert_eq!(issue["replacement"], *replacement, "{context}");
                        assert!(
                            issue["proof"]["facts"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .any(|f| f["key"] == "edit_policy" && f["value"] == "review_only"),
                            "{context}"
                        );
                    }
                    Replace(replacement) => {
                        assert_eq!(
                            predicates.next().and_then(|i| i["replacement"].as_str()),
                            Some(*replacement),
                            "{context}"
                        );
                    }
                }
                assert!(predicates.next().is_none(), "{context}");
            }
        }
    }
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn fix_keeps_review_spans_and_applies_only_the_proven_edit_once() {
    let prefix = "Доступно изложенная теория помогает учиться. Я то письмо отправил вчера. Он это место уже видел. Я ничего не добавил. Учёные исследовали оружие готов. Материалы доступны зимой. Писатель известен своими книгами. Я помогу утром. Закончим проверку вечером. Запах гари быстро исчез. Преодолеть сбой удалось быстро. Трамвайный маршрут изменили утром. Уверенности не было ни в прогнозе, ни в расписании. Ты вряд ли успеешь на поезд. На стене появились яркие пятно.";
    let original = format!("{prefix} Ты вряд ли успеете вовремя. Ли буду на встрече.");
    let expected = format!("{prefix} Ты вряд ли успеете вовремя. Ли будет на встрече.");
    for profile in ["chat", "strict"] {
        for (input, count) in [(&original, 1), (&expected, 0)] {
            let result: Value = serde_json::from_slice(&run("fix", profile, true, input)).unwrap();
            assert_eq!(result["text"], expected, "{profile}: {result}");
            assert_eq!(result["applied_fixes"], count, "{profile}: {result}");
        }
    }
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn modal_verb_is_tappable_only_against_the_same_context() {
    use orthos::{
        CheckOptions, Checker, Corpus, MorphAnalyzer, Profile, RuleId,
        apply_editor_issue_replacements, apply_verified_issue_replacements,
        morph::IndexedMorphAnalyzer, retain_postcondition_safe_fix_closure,
    };

    let path = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full cache path");
    let morph = IndexedMorphAnalyzer::open(path, true, 1).unwrap();
    assert!(morph.has_large_opencorpora());
    let checker = Checker::with_morph_analyzer(Corpus::load_embedded().unwrap(), morph);
    for profile in [Profile::Chat, Profile::Strict] {
        let mut options = CheckOptions::default();
        options.rule_filter.profile = profile;
        options
            .rule_filter
            .include_rule_ids
            .insert(RuleId::new(RULE).unwrap());
        let text = "Ты вряд ли успеете на поезд.";
        let check = |s: &str| checker.check_with_options(s, &options);
        let checked = check(text).unwrap();
        let [issue] = checked.issues() else {
            panic!("{:?}", checked.issues())
        };
        assert_eq!(&text[issue.span.start..issue.span.end], "успеете");
        assert_eq!(issue.replacement.as_deref(), Some("успеешь"));
        assert_eq!(
            apply_verified_issue_replacements(text, checked.checked_issues()).text(),
            text
        );
        let changed = "Вы вряд ли успеете на поезд.";
        assert_eq!(
            apply_editor_issue_replacements(changed, checked.checked_issues()).text(),
            changed
        );
        let editor = apply_editor_issue_replacements(text, checked.checked_issues());
        let safe = retain_postcondition_safe_fix_closure(text, &checked, editor, check).unwrap();
        assert_eq!(safe.text(), "Ты вряд ли успеешь на поезд.");
        assert_eq!((safe.stage_count(), safe.applied_count()), (1, 1));
    }
}
