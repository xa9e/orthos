//! ORTHOS_TEST_PRODUCTION_CACHE=... cargo test --test chat_dative_review -- --include-ignored
use orthos::{
    CheckOptions, Checker, Corpus, DiagnosticProofKind, ExecutionStrategy, MorphAnalyzer, Profile,
    RuleId, apply_editor_issue_replacements, apply_verified_issue_replacements,
    morph::IndexedMorphAnalyzer, retain_postcondition_safe_fix_closure,
};

const DIRECT: &str = "ru.grammar.preposition_government_basic";
const GROUP: &str = "ru.grammar.preposition_nominal_group_government_basic";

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
fn a_fixture_and_an_explicit_document_rule_are_not_the_live_dative_profile() {
    let checker = Checker::new(Corpus::load_embedded().unwrap());
    let text = "Согласно важному приказа, встреча перенесена.";
    // The fixture can inflect the noun, but cannot rule out homonyms.
    let mut options = chat();
    assert!(
        checker
            .check_with_options(text, &options)
            .unwrap()
            .issues()
            .is_empty()
    );
    options
        .rule_filter
        .include_rule_ids
        .insert(RuleId::new(GROUP).unwrap());
    let checked = checker.check_with_options(text, &options).unwrap();
    let [issue] = checked.issues() else {
        panic!("expected one document issue")
    };
    assert_eq!(
        issue.replacement.as_deref(),
        Some("Согласно важному приказу")
    );
    assert!(issue.proof.as_ref().unwrap().is_actionable());
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn only_the_erroneous_noun_is_tappable_and_bulk_fix_cannot_apply_it() {
    for supplement in [false, true] {
        let checker = production(supplement);
        let options = chat();
        let check = |s: &str| checker.check_with_options(s, &options);
        for (text, rule, observed, expected) in [
            ("😅 согласно приказа", DIRECT, "приказа", "приказу"),
            (
                "Вопреки прогнозов синоптиков",
                DIRECT,
                "прогнозов",
                "прогнозам",
            ),
            ("вопреки расчётов", DIRECT, "расчётов", "расчётам"),
            ("вопреки расчетов", DIRECT, "расчетов", "расчетам"),
            ("согласно контракта", DIRECT, "контракта", "контракту"),
            ("действуем согласно закона", DIRECT, "закона", "закону"),
            ("согласно условий контракта", DIRECT, "условий", "условиям"),
            ("согласно трудовому кодекса", GROUP, "кодекса", "кодексу"),
            ("согласно важному решения суда", GROUP, "решения", "решению"),
            ("вопреки общим ожиданий", GROUP, "ожиданий", "ожиданиям"),
            (
                "Согласно важному приказа, встреча перенесена.",
                GROUP,
                "приказа",
                "приказу",
            ),
        ] {
            let checked = check(text).unwrap();
            let [issue] = checked.issues() else {
                panic!("{text}: {:?}", checked.issues())
            };
            assert_eq!(issue.rule_id, rule, "{text}");
            assert_eq!(&text[issue.span.start..issue.span.end], observed);
            assert_eq!(issue.replacement.as_deref(), Some(expected));
            let proof = issue.proof.as_ref().unwrap();
            assert_eq!(proof.kind(), DiagnosticProofKind::GovernmentConflict);
            assert!(proof.is_review_only() && !proof.is_actionable());
            assert!(proof.facts().iter().any(|f|
                f.key == "opencorpora_lemma_id" && f.value.starts_with("opencorpora:")
            ));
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
        }
    }
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn no_proposal_on_competing_readings_wrong_modifiers_or_unsafe_boundaries() {
    for supplement in [false, true] {
        let checker = production(supplement);
        for text in [
            "согласно приказу",
            "вопреки прогнозам",
            "согласно инструкции",
            "согласно правилам",
            "согласно договора",
            "согласно графика",
            "согласно решения суда",
            "согласно правил",
            "согласно Петрова",
            "вопреки франка",
            "согласно двух приказов",
            "согласно трудового кодекса",
            "согласно первому приказа",
            "согласно его приказа",
            "согласно важным приказа",
            "согласно главному важному приказа",
            "согласно условий и правил",
            "согласно приказа нового",
            "ожиданиям вопреки приказа не было",
            "руководство согласно приказа не менять",
            "они согласно кивнули",
            "согласно: приказа",
            "согласно\nприказа",
            "согласно\u{2028}приказа",
            "слово «согласно приказа»",
            "пример: «вопреки прогноза»",
            "согласно приказа.рф",
            "согласно приказа\u{301}",
            "согласно приказа\u{200d}текст",
            "согласно приказа+контекст",
            "согласно приказа%20нового",
            "согласно приказа:ключ",
            "@действуем согласно приказа",
            "согласно приказа.txt",
            "#согласно приказа",
            "/согласно приказа",
            "согласно приказа@example.com",
            "согласно @приказа",
            "согласно Бюджета",
            "вопреки OCR-отчёта",
            "благодаря приказа",
            "к дом",
        ] {
            let checked = checker.check_with_options(text, &chat()).unwrap();
            assert!(
                !checked
                    .issues()
                    .iter()
                    .any(|issue| issue.rule_id == DIRECT || issue.rule_id == GROUP),
                "{text}: {:?}",
                checked.issues()
            );
        }
    }
}

#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn the_editor_rechecks_the_controller_and_explicit_filters_keep_document_semantics() {
    let checker = production(false);
    let mut options = chat();
    let text = "согласно приказа";
    let checked = checker.check_with_options(text, &options).unwrap();
    assert_eq!(checked.issues().len(), 1);
    let stale = "накануне приказа";
    assert_eq!(text.len(), stale.len());
    for stale in [
        stale,
        "согласно приказа.txt",
        "согласно приказа2",
        "согласно приказ",
    ] {
        assert!(
            apply_editor_issue_replacements(stale, checked.checked_issues())
                .applied()
                .is_empty()
        );
    }
    options.execution_strategy = ExecutionStrategy::DeterministicParallel;
    assert_eq!(
        checked.issues(),
        checker.check_with_options(text, &options).unwrap().issues()
    );
    let rule = RuleId::new(DIRECT).unwrap();
    options.rule_filter.exclude_rule_ids.insert(rule.clone());
    assert!(
        checker
            .check_with_options(text, &options)
            .unwrap()
            .issues()
            .is_empty()
    );

    options.rule_filter.exclude_rule_ids.clear();
    options.rule_filter.include_rule_ids.insert(rule);
    for profile in [Profile::Chat, Profile::Default, Profile::Strict] {
        options.rule_filter.profile = profile;
        let ordinary = checker.check_with_options(text, &options).unwrap();
        assert_eq!(
            apply_verified_issue_replacements(text, ordinary.checked_issues()).text(),
            "согласно приказу"
        );
    }
}

/// Extra pairs written after the first implementation, not a precision
/// estimate for running text. Abstention on ambiguous inputs is deliberate;
/// a wrong edit, bulk change or warning on a clean counterpart is not.
#[test]
#[ignore = "requires full OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn paired_dative_panel_measures_exact_editor_edits_and_clean_counterparts() {
    let pairs = include_str!("../testdata/fixtures/practical/chat_dative_pairs.tsv")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split_once('\t').expect("input and correction"))
        .collect::<Vec<_>>();
    assert_eq!(pairs.len(), 58);
    let options = chat();
    for supplement in [false, true] {
        let checker = production(supplement);
        let check = |s: &str| checker.check_with_options(s, &options);
        let mut hits = 0;
        for &(text, expected) in &pairs {
            assert_ne!(text, expected);
            let clean = check(expected).unwrap();
            assert!(
                clean.issues().is_empty(),
                "{expected}: {:?}",
                clean.issues()
            );
            let checked = check(text).unwrap();
            if checked.issues().is_empty() {
                continue;
            }
            let [issue] = checked.issues() else {
                panic!("{text}: {:?}", checked.issues())
            };
            assert!(issue.rule_id == DIRECT || issue.rule_id == GROUP, "{text}");
            assert!(issue.proof.as_ref().unwrap().is_review_only());
            let automatic = apply_verified_issue_replacements(text, checked.checked_issues());
            assert_eq!(automatic.text(), text);
            let editor = apply_editor_issue_replacements(text, checked.checked_issues());
            let safe =
                retain_postcondition_safe_fix_closure(text, &checked, editor, check).unwrap();
            assert_eq!(safe.text(), expected, "{text}");
            assert_eq!((safe.stage_count(), safe.applied_count()), (1, 1));
            hits += 1;
        }
        eprintln!("dative panel: supplement={supplement} {hits}/58 exact, 58/58 clean");
        assert!(hits >= 48, "only {hits}/58 exact");
    }
}
