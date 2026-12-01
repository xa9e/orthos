use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile, RuleId};
use std::path::PathBuf;

const RULE_ID: &str = "ru.grammar.preposition_government_expanded";

fn checker() -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "друга\tдруг\tNOUN\tgender=masc|number=sing|case=gen|animacy=anim\n\
         другу\tдруг\tNOUN\tgender=masc|number=sing|case=dat|animacy=anim\n\
         образца\tобразец\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
         образцу\tобразец\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n\
         приказа\tприказ\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
         приказу\tприказ\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n\
         неделю\tнеделя\tNOUN\tgender=fem|number=sing|case=acc|animacy=inan\n\
         недели\tнеделя\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
         неделе\tнеделя\tNOUN\tgender=fem|number=sing|case=dat|animacy=inan\n\
         сбою\tсбой\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n\
         сбоя\tсбой\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
         ошибке\tошибка\tNOUN\tgender=fem|number=sing|case=dat|animacy=inan\n\
         ошибки\tошибка\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
         договором\tдоговор\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n\
         договору\tдоговор\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n\
         случаям\tслучай\tNOUN\tgender=masc|number=plur|case=dat|animacy=inan\n\
         случаев\tслучай\tNOUN\tgender=masc|number=plur|case=gen|animacy=inan\n\
         ключом\tключ\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n\
         ключа\tключ\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n\
         дождём\tдождь\tNOUN\tgender=masc|number=sing|case=ins|animacy=inan\n\
         дождь\tдождь\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
         аварии\tавария\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
         аварией\tавария\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n\
         тому\tтот\tNPRO\tgender=neut|number=sing|case=dat\n\
         того\tтот\tNPRO\tgender=neut|number=sing|case=gen\n\
         вступил\tвступить\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|aspect=perf\n\
         ввёл\tввести\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|aspect=perf\n\
         новый\tновый\tADJ\tgender=masc|number=sing|case=nom|degree=pos\n\
         закон\tзакон\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n\
         закон\tзакон\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n\
         согласно\tсогласно\tPREP\tcase=dat\n\
         важного\tважный\tADJ\tgender=masc|number=sing|case=gen|degree=pos\n\
         приказа\tприказ\tNOUN\tgender=masc|number=sing|case=gen|animacy=inan\n",
    );
    Checker::with_morph_lexicon(corpus, morph)
}

fn options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
        .rule_filter
        .include_rule_ids
        .insert(RuleId::new(RULE_ID).unwrap());
    options
}

fn expanded_issues(text: &str) -> Vec<orthos::Issue> {
    checker()
        .check_with_options(text, &options())
        .expect("checker succeeds")
        .into_issues()
        .into_iter()
        .filter(|issue| issue.rule_id == RULE_ID)
        .collect()
}

fn all_issues(text: &str) -> Vec<orthos::Issue> {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    checker()
        .check_with_options(text, &options)
        .expect("checker succeeds")
        .into_issues()
}

#[test]
fn detects_normatively_unambiguous_expanded_government() {
    for text in [
        "Навстречу друга вышел дежурный.",
        "Подобно образца устроен новый модуль.",
        "Соответственно приказа сервис остановили.",
        "В течение неделю сервис работал стабильно.",
        "В продолжение неделе шли проверки.",
        "По причине сбою запуск перенесли.",
        "Ввиду ошибке миграцию остановили.",
        "В силу договором обязательство сохраняется.",
        "За исключением случаям правило действует всегда.",
        "Посредством ключом запрос подписали.",
        "Несмотря на дождём, запуск состоялся.",
        "Изменение внесли в соответствии с договору.",
        "В связи с аварии сервис остановили.",
    ] {
        let issues = expanded_issues(text);
        assert_eq!(
            issues.len(),
            1,
            "expected one expanded-government issue: {text}; {issues:?}"
        );
        assert!(
            issues[0].replacement.is_none(),
            "expanded fixes stay diagnostic-only: {text}"
        );
    }
}

#[test]
fn accepts_correct_cases_and_clean_homonym_contexts() {
    for text in [
        "Навстречу другу вышел дежурный.",
        "Подобно образцу устроен новый модуль.",
        "Соответственно приказу сервис остановили.",
        "В течение недели сервис работал стабильно.",
        "В продолжение недели шли проверки.",
        "По причине сбоя запуск перенесли.",
        "Ввиду ошибки миграцию остановили.",
        "В силу договора обязательство сохраняется.",
        "За исключением случаев правило действует всегда.",
        "Посредством ключа запрос подписали.",
        "Несмотря на дождь, запуск состоялся.",
        "Изменение внесли в соответствии с договором.",
        "В связи с аварией сервис остановили.",
        "Он вышел навстречу.",
        "Подобно тому как работал прежний модуль, новый пишет журнал.",
        "A и B соответственно.",
        "Соответственно, приказа в журнале нет.",
    ] {
        assert!(expanded_issues(text).is_empty(), "unexpected issue: {text}");
    }
}

#[test]
fn suppresses_podobno_conjunction_even_when_following_form_has_wrong_case() {
    assert!(
        expanded_issues("Подобно того как работал прежний модуль, новый пишет журнал.").is_empty()
    );
}

#[test]
fn suppresses_lexicalized_v_silu_resultative_phrase() {
    for text in [
        "Вчера вступил в силу новый закон.",
        "Суд ввёл в силу закон.",
    ] {
        assert!(expanded_issues(text).is_empty(), "unexpected issue: {text}");
    }
}

#[test]
fn core_owned_group_conflict_is_not_reported_twice() {
    let issues = all_issues("Согласно важного приказа встреча перенесена.")
        .into_iter()
        .filter(|issue| {
            matches!(
                issue.rule_id.as_str(),
                "ru.grammar.preposition_government_basic"
                    | "ru.grammar.preposition_nominal_group_government_basic"
                    | RULE_ID
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        issues.len(),
        1,
        "government diagnostics must not duplicate: {issues:?}"
    );
}

#[test]
fn detects_unknown_modifier_head_group_from_consistent_surface_case_evidence() {
    let issues = expanded_issues("Команда работает согласно утверждённую инструкцию.");
    assert_eq!(
        issues.len(),
        1,
        "expected expanded government issue: {issues:?}"
    );
    assert_eq!(
        &"Команда работает согласно утверждённую инструкцию."
            [issues[0].span.start..issues[0].span.end],
        "согласно утверждённую инструкцию"
    );
}

#[test]
fn surface_fallback_requires_consistent_multiword_evidence() {
    for text in [
        "Клиент действует согласно опубликованному регламенту.",
        "Несмотря на новую спецификацию, запуск состоялся.",
        "Клиент действует согласно спецификацию.",
    ] {
        assert!(expanded_issues(text).is_empty(), "unexpected issue: {text}");
    }

    let issues = expanded_issues("В течение прошлую неделю сервис работал стабильно.");
    assert_eq!(
        issues.len(),
        1,
        "expected paired surface evidence: {issues:?}"
    );
}

#[test]
fn surface_fallback_does_not_treat_a_following_subject_as_a_modifier_head() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let checker = Checker::new(Corpus::load_dir(root.join("rules")).unwrap());
    for text in [
        "Вопреки прогнозу дождь закончился к полудню.",
        "Вопреки плану поезд прибыл раньше.",
        "Благодаря инженеру сервер работает.",
    ] {
        let issues = checker
            .check_with_options(text, &options())
            .unwrap()
            .into_issues();
        assert!(issues.is_empty(), "{text}: {issues:?}");
    }
}
