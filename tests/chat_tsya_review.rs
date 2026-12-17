//! ORTHOS_TEST_PRODUCTION_CACHE=... cargo test --test chat_tsya_review -- --include-ignored
use orthos::{
    CheckOptions, Checker, Corpus, DiagnosticProofKind, ExecutionStrategy, MorphAnalyzer,
    MorphLexicon, Profile, RuleId, StatusFilter, apply_editor_issue_replacements,
    apply_verified_issue_replacements, morph::IndexedMorphAnalyzer,
    retain_postcondition_safe_fix_closure,
};

const ID: &str = "ru.orthography.tsya_tsya_context_heuristic";

fn isolated(profile: Profile) -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = profile;
    options
        .rule_filter
        .include_rule_ids
        .insert(RuleId::new(ID).unwrap());
    options
        .rule_filter
        .statuses
        .insert(StatusFilter::Implemented);
    options
}

fn production(supplement: bool) -> Checker {
    let path = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full dictionary");
    let model = IndexedMorphAnalyzer::open(path, supplement, 1).unwrap();
    assert!(model.has_large_opencorpora());
    Checker::with_morph_analyzer(Corpus::load_embedded().unwrap(), model).with_rule_worker_limit(2)
}

#[test]
fn a_partial_cache_cannot_license_new_contexts_or_editor_edits() {
    let model = MorphLexicon::parse_tsv(concat!(
        "двери\tдверь\tNOUN\tplur|nomn|inan\t\t\topencorpora\n",
        "откроются\tоткрыться\tVERB\t3per|indc|futr|plur\t\t\topencorpora\n",
        "учиться\tучиться\tVERB\tINFN|impf\t\t\topencorpora\n",
    ));
    assert!(!model.has_large_opencorpora());
    let checker = Checker::with_morph_lexicon(Corpus::load_embedded().unwrap(), model);
    let options = isolated(Profile::Chat);
    let text = "Двери откроються.";
    assert!(
        checker
            .check_with_options(text, &options)
            .unwrap()
            .issues()
            .is_empty()
    );
    let text = "Надо учится.";
    let checked = checker.check_with_options(text, &options).unwrap();
    assert_eq!(checked.issues().len(), 1); // old diagnostic, no review authority
    assert_eq!(
        apply_editor_issue_replacements(text, checked.checked_issues()).text(),
        text
    );
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn finite_and_infinitive_contexts_have_one_exact_reviewable_edit() {
    for supplement in [false, true] {
        let checker = production(supplement);
        let mut chat = CheckOptions::default();
        chat.rule_filter.profile = Profile::Chat;
        for options in [chat, isolated(Profile::Strict)] {
            let check = |s: &str| checker.check_with_options(s, &options);
            for (text, observed, expected) in [
                ("Наш поезд может задержатся.", "задержатся", "задержаться"),
                ("Она не может остановится.", "остановится", "остановиться"),
                (
                    "Сможешь зарегистрироватся?",
                    "зарегистрироватся",
                    "зарегистрироваться",
                ),
                ("Мне придётся извинится.", "извинится", "извиниться"),
                ("Она готова согласится.", "согласится", "согласиться"),
                ("Она начала готовится.", "готовится", "готовиться"),
                ("Ему хочется выспатся.", "выспатся", "выспаться"),
                ("Не забудьте записатся.", "записатся", "записаться"),
                ("Торопится не надо.", "Торопится", "Торопиться"),
                ("Извинится ещё не поздно.", "Извинится", "Извиниться"),
                ("Мальчик учиться в школе.", "учиться", "учится"),
                ("Птицы бояться грома.", "бояться", "боятся"),
                ("Новые двери открываються.", "открываються", "открываются"),
                ("К утру озеро покроеться льдом.", "покроеться", "покроется"),
                (
                    "К утру число звонков увеличиться.",
                    "увеличиться",
                    "увеличится",
                ),
                ("Стоимость билетов измениться.", "измениться", "изменится"),
                (
                    "Проверь, когда откроються двери.",
                    "откроються",
                    "откроются",
                ),
                ("Где встречаються группы?", "встречаються", "встречаются"),
                ("🤔 нужно торопится", "торопится", "торопиться"),
                ("Надо учится.", "учится", "учиться"),
                ("Он учиться.", "учиться", "учится"),
            ] {
                let checked = check(text).unwrap();
                let [issue] = checked.issues() else {
                    panic!("{text}: {:?}", checked.issues())
                };
                assert_eq!(issue.rule_id, ID, "{text}");
                assert_eq!(&text[issue.span.start..issue.span.end], observed);
                assert_eq!(issue.replacement.as_deref(), Some(expected));
                let proof = issue.proof.as_ref().unwrap();
                assert_eq!(proof.kind(), DiagnosticProofKind::LexicalConflict);
                assert!(proof.is_review_only() && !proof.is_actionable());
                assert_eq!(
                    apply_verified_issue_replacements(text, checked.checked_issues()).text(),
                    text
                );
                let edited = apply_editor_issue_replacements(text, checked.checked_issues());
                let safe =
                    retain_postcondition_safe_fix_closure(text, &checked, edited, check).unwrap();
                assert_eq!(safe.text(), text.replacen(observed, expected, 1), "{text}");
                assert_eq!((safe.applied_count(), safe.stage_count()), (1, 1));
                assert!(
                    check(safe.text()).unwrap().issues().is_empty(),
                    "{}",
                    safe.text()
                );
                let stale = format!("{text} ещё");
                assert_eq!(
                    apply_editor_issue_replacements(&stale, checked.checked_issues()).text(),
                    stale
                );
            }
        }
    }
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn missing_evidence_ambiguous_infinitives_and_opaque_fragments_are_quiet() {
    let checker = production(true);
    let mut parallel = isolated(Profile::Chat);
    parallel.execution_strategy = ExecutionStrategy::DeterministicParallel;
    for text in [
        "Может случится чудо.",
        "Завтра может случится чудо.",
        "Может, получится.",
        "Письма может задержатся.",
        "Она начал учится.",
        "Он может вернётся ли?",
        "Птицы бояться перестали.",
        "Он учиться не хочет.",
        "Дети учиться не обязаны.",
        "Учитель учиться в столицу приехал.",
        "Птицы бояться",
        "Ученик учиться не",
        "Замечательная идея встретиться.",
        "Пора учиться.",
        "Время встретиться.",
        "Когда встретиться?",
        "Где встретиться детям?",
        "Учится поздно.",
        "Мне спится.",
        "Надо спится.",
        "Кто учиться, кто работать?",
        "Он учиться, а не работать приехал.",
        "Наш поезд может\nзадержатся.",
        "Наш поезд\u{2028}может задержатся.",
        "Наш поезд может, задержится.",
        "Надо? Учится ребёнок.",
        "Птицы бояться.тест",
        "Надо учится.exe",
        "нужно учиТся",
        "надо учится@example.org",
        "«Он учиться» — ошибка.",
        "Я знаю, как пишется «надо учится».",
        "`Письма храняться`",
        "#документы храняться",
        "нужно учится()",
        "Надо учи-и-тся.",
        "Уроки учиться в школе.",
        "Надо учиться.",
    ] {
        let checked = checker.check_with_options(text, &parallel).unwrap();
        assert!(
            checked.issues().is_empty(),
            "{text}: {:?}",
            checked.issues()
        );
    }
}
