//! ORTHOS_TEST_PRODUCTION_CACHE=... cargo test --test productive_spelling_review -- --include-ignored
use orthos::{
    CheckOptions, Checker, Corpus, ExecutionStrategy, MorphAnalyzer, Profile, RuleId,
    apply_editor_issue_replacements, apply_verified_issue_replacements,
    morph::IndexedMorphAnalyzer, retain_postcondition_safe_fix_closure,
};

const RULE: &str = "ru.orthography.cyrillic_lexicon_typo_basic";
const SPELLING: &str = "productive_spelling_edit";
const PARTICLE: &str = "productive_particle_boundary";

fn production(supplement: bool) -> Checker {
    let path = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full cache path");
    let model = IndexedMorphAnalyzer::open(path, supplement, 1).unwrap();
    assert!(model.has_large_opencorpora());
    Checker::with_morph_analyzer(Corpus::load_embedded().unwrap(), model)
}

fn chat(isolated: bool) -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Chat;
    if isolated {
        options
            .rule_filter
            .include_rule_ids
            .insert(RuleId::new(RULE).unwrap());
    }
    options
}

#[test]
#[ignore = "requires full indexed OpenCorpora"]
fn isolated_search_and_exact_chat_routes_do_not_share_fix_authority() {
    for supplement in [false, true] {
        let checker = production(supplement);
        // Rebuild the active plan in both directions. Exact-map forms yield
        // manual suggestions even with that entire family switched off.
        for isolated in [true, false, true] {
            let mut options = chat(isolated);
            if !isolated {
                options.execution_strategy = ExecutionStrategy::DeterministicParallel;
            }
            let check = |text: &str| checker.check_with_options(text, &options);
            for (text, observed, expected, kind, exact) in [
                (
                    "если подумать обстрактно, можно решить",
                    "обстрактно",
                    "абстрактно",
                    SPELLING,
                    true,
                ),
                ("мы врятли успеем", "врятли", "вряд ли", PARTICLE, true),
                (
                    "🙂 он ответилбы раньше",
                    "ответилбы",
                    "ответил бы",
                    PARTICLE,
                    false,
                ),
                (
                    "🙂 Докумнеты на столе",
                    "Докумнеты",
                    "Документы",
                    SPELLING,
                    false,
                ),
                (
                    "мы изменили олгоритм",
                    "олгоритм",
                    "алгоритм",
                    SPELLING,
                    false,
                ),
            ] {
                let checked = check(text).unwrap();
                let [issue] = checked.issues() else {
                    panic!("unexpected diagnostics for {text}: {:?}", checked.issues());
                };
                assert_eq!(&text[issue.span.start..issue.span.end], observed);
                assert_eq!(issue.replacement.as_deref(), Some(expected));
                let corrected = text.replacen(observed, expected, 1);
                let automatic = apply_verified_issue_replacements(text, checked.checked_issues());
                if exact && !isolated {
                    assert_ne!(issue.rule_id, RULE);
                    assert_eq!(automatic.text(), corrected);
                } else {
                    assert_eq!(issue.rule_id, RULE);
                    let proof = issue.proof.as_ref().unwrap();
                    assert!(proof.is_review_only() && !proof.is_actionable());
                    assert_eq!(proof.conflict().unwrap().kind, kind);
                    assert_eq!(automatic.text(), text);
                }
                let editor = apply_editor_issue_replacements(text, checked.checked_issues());
                let safe =
                    retain_postcondition_safe_fix_closure(text, &checked, editor, check).unwrap();
                assert_eq!(safe.text(), corrected);
                assert_eq!((safe.stage_count(), safe.applied_count()), (1, 1));
            }
        }
    }
}

#[test]
#[ignore = "requires full indexed OpenCorpora"]
fn rejects_stale_source_and_leaves_repeats_alone() {
    let checker = production(false);
    let check = |text: &str| checker.check_with_options(text, &chat(false)).unwrap();
    let original = "читаю «олгоритм»";
    let checked = check(original);
    let issues = checked.checked_issues();
    assert_eq!(
        apply_editor_issue_replacements(original, issues).text(),
        "читаю «алгоритм»"
    );
    // Identical offsets and adjacent characters, different mention cue.
    let stale = "слово «олгоритм»";
    assert_eq!(original.len(), stale.len());
    assert!(check(stale).issues().is_empty());
    assert!(
        apply_editor_issue_replacements(stale, issues)
            .applied()
            .is_empty()
    );
    assert!(
        serde_json::to_value(&checked)
            .unwrap()
            .get("review_input")
            .is_none()
    );

    let mixed = "докумнеты, демократтия, сервр";
    let checked = check(mixed);
    assert_eq!(checked.issues().len(), 2);
    assert!(checked.issues().iter().all(|i| i.rule_id == RULE));
    assert_eq!(
        apply_verified_issue_replacements(mixed, checked.checked_issues()).text(),
        "докумнеты, демократтия, сервер"
    );
    assert_eq!(
        apply_editor_issue_replacements(mixed, checked.checked_issues()).text(),
        "документы, демократтия, сервер"
    );
}

#[test]
#[ignore = "requires full indexed OpenCorpora"]
fn repeated_keystrokes_are_not_spelling_evidence() {
    let checker = production(false);
    for profile in [Profile::Chat, Profile::Default, Profile::Strict] {
        let mut options = chat(false);
        options.rule_filter.profile = profile;
        for text in [
            "Серверр недоступен.",
            "Демократтия.",
            "Спасииибо.",
            "Привеет.",
            "Привееет.",
            "Ураааа!",
            "Он бродии.",
            "Мы бродии.",
        ] {
            let checked = checker.check_with_options(text, &options).unwrap();
            assert_eq!(
                apply_verified_issue_replacements(text, checked.checked_issues()).text(),
                text,
                "{profile:?}: {text}"
            );
            // A separate contextual rule can offer a different ending,
            // but a bare repeat must not even become a manual deletion.
            assert!(
                checked.issues().iter().all(|issue| {
                    issue.replacement.as_ref().is_none_or(|replacement| {
                        replacement.chars().count()
                            >= text[issue.span.start..issue.span.end].chars().count()
                    })
                }),
                "{profile:?}: {text}: {:?}",
                checked.issues()
            );
        }
    }
}

#[test]
#[ignore = "requires full indexed OpenCorpora"]
fn keep_known_ambiguous_incomplete_and_protected_tokens_even_when_isolated() {
    let checker = production(false);
    let options = chat(true);
    for text in [
        "компьютерр",
        "прооостите",
        "устааал",
        "Ооочень",
        "сказали",
        "столбы",
        "разработчки",
        "спутнки",
        "докумен",
        "врутли",
        "ты недосыпаеш",
        "ты неотвечаеш",
        "заходите строго поочериди",
        "наберу тебя после созвона",
        "чисто",
        "мы Докумнеты",
        "ДОКУМНЕТЫ",
        "оЛгоритм",
        "слово «докумнеты»",
        "«олгоритм» пишется с ошибкой",
        "докумнеты.пдф",
        "id=докумнеты",
        "докумнеты()",
        "докумнеты::",
        "докумнеты\u{301}",
        "#докумнеты",
        "@докумнеты",
        "<докумнеты>",
        "https://example.org/докумнеты",
        "слово «врятли»",
        "модуль.ответилбы",
        "ответилбы_2",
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
#[ignore = "requires full indexed OpenCorpora"]
fn limits_distinct_unknown_searches_not_repeated_words_or_exact_fixes() {
    let checker = production(false);
    let options = chat(false);
    let check = |text: &str| checker.check_with_options(text, &options).unwrap();
    let unknowns = ('а'..='о')
        .map(|letter| format!("щцхцщжх{letter}"))
        .collect::<Vec<_>>();
    assert_eq!(unknowns.len(), 15);
    let text = format!(
        "олгоритм {} докумнеты олгоритм демократтия сервр врятли",
        unknowns.join(" ")
    );
    let checked = check(&text);
    let corrected: Vec<_> = checked
        .issues()
        .iter()
        .filter_map(|i| i.replacement.as_deref())
        .collect();
    assert_eq!(corrected, ["алгоритм", "алгоритм", "сервер", "вряд ли"]);
    let repeated = format!("{} докумнеты", "олгоритм ".repeat(24));
    let checked = check(&repeated);
    assert_eq!(checked.issues().len(), 25);
    assert_eq!(
        checked.issues().last().unwrap().replacement.as_deref(),
        Some("документы")
    );
}

#[test]
#[cfg(feature = "cli")]
#[ignore = "requires full indexed OpenCorpora"]
fn cli_stream_and_fix_enforce_the_same_policy() {
    use serde_json::{Value, json};
    use std::io::Write;
    use std::process::{Command, Stdio};

    let invoke = |args: &[&str], input: &str| {
        let mut process = Command::new(env!("CARGO_BIN_EXE_orthos"))
            .args(args)
            .args([
                "--no-config",
                "--no-curated-morph-supplement",
                "--require-production",
                "--require-indexes",
                "--morph-lexicon",
            ])
            .arg(std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").unwrap())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        process
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let output = process.wait_with_output().unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    };
    let input = ["обстрактно", "врятли", "вряд", "врятли", "обстрактно"]
        .into_iter()
        .enumerate()
        .map(|(i, text)| format!("{}\n", json!({"version":1,"id":i,"text":text})))
        .collect::<String>();
    let output = invoke(
        &[
            "check-jsonl",
            "--profile",
            "chat",
            "--max-cached-morph-forms",
            "1",
            "--rule-id",
            RULE,
        ],
        &input,
    );
    let rows = output
        .lines()
        .map(|r| serde_json::from_str::<Value>(r).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0]["issues"], rows[4]["issues"]);
    assert_eq!(rows[1]["issues"], rows[3]["issues"]);
    assert_eq!(rows[2]["issues"], json!([]));
    for (index, expected) in [(0, "абстрактно"), (1, "вряд ли")] {
        let issue = &rows[index]["issues"][0];
        assert_eq!(issue["replacement"], expected);
        assert!(
            issue["proof"]["facts"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["key"] == "edit_policy" && f["value"] == "review_only")
        );
    }
    for profile in ["chat", "default", "strict"] {
        let text = "Мы изменили олгоритм.";
        let output = invoke(
            &["fix", "--profile", profile, "--quiet", "--format", "json"],
            text,
        );
        let result: Value = serde_json::from_str(&output).unwrap();
        assert_eq!(result["text"], text);
        assert_eq!(result["applied_fixes"], 0);
        assert_eq!(result["skipped"][0]["reason"], "insufficient_confidence");
    }
}
