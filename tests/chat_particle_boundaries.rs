//! No production morphology, no positive generated examples. Run with:
//! ORTHOS_TEST_PRODUCTION_CACHE=... cargo test --test chat_particle_boundaries -- --include-ignored
use orthos::{
    CheckOptions, Checker, Corpus, MorphAnalyzer, MorphLexicon, Profile, RuleId,
    apply_editor_issue_replacements, apply_verified_issue_replacements,
    morph::IndexedMorphAnalyzer, retain_postcondition_safe_fix_closure,
};

const RULE: &str = "ru.orthography.cyrillic_lexicon_typo_basic";

fn chat() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Chat;
    options
}

fn protected(checker: &Checker, options: &CheckOptions, word: &str) {
    for sample in [
        "@{}",
        "#{}",
        "{}_key",
        "{}.пдф",
        "объект.{}",
        "ключ={}",
        "+{}",
        "метод {}()",
        "тип::{}",
        "{}::ключ",
        "<{}>",
        "{}\u{301}",
        "\u{200b}{}",
        "слово «{}»",
        "фраза: «{}»",
        "«{}» пишется с ошибкой",
        "https://пример.рф/{}",
    ] {
        let text = sample.replace("{}", word);
        let checked = checker.check_with_options(&text, options).unwrap();
        assert!(
            checked.issues().is_empty(),
            "{text}: {:?}",
            checked.issues()
        );
    }
}

#[test]
fn chat_protects_legacy_exact_hits_but_not_ordinary_speech() {
    // This tests the guards, not dictionary coverage. Even an empty analyzer
    // must not authorize the existing YAML map to edit an opaque atom.
    let checker =
        Checker::with_morph_lexicon(Corpus::load_embedded().unwrap(), MorphLexicon::empty());
    let options = chat();
    protected(&checker, &options, "врятли");
    for (text, expected) in [
        ("он сказал: «врятли»", "он сказал: «вряд ли»"),
        ("врятли.пдф и врятли.", "врятли.пдф и вряд ли."),
        ("🤔 #врятли,врятли", "🤔 #врятли,вряд ли"),
    ] {
        let checked = checker.check_with_options(text, &options).unwrap();
        let plan = apply_verified_issue_replacements(text, checked.checked_issues());
        assert_eq!(plan.text(), expected, "{text}");
    }
}

#[test]
#[ignore = "requires indexed OpenCorpora; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn full_release_preserves_lexical_competitors_and_only_offers_a_manual_edit() {
    let path = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full cache path");
    for isolate in [false, true] {
        let model = IndexedMorphAnalyzer::open(&path, !isolate, 1).unwrap();
        assert!(model.has_large_opencorpora());
        // Real dictionary collisions: «жалобы» / «жало бы» and
        // «прешли» (прейти) / «прёшь ли». The intact word wins.
        for word in [
            "жалобы",
            "жало",
            "прешли",
            "прёшь",
            "врут",
            "врёт",
            "мок",
            "мог",
        ] {
            assert!(!model.analyze(word).is_empty(), "{word}");
        }
        let checker = Checker::with_morph_analyzer(Corpus::load_embedded().unwrap(), model);
        let mut options = chat();
        if isolate {
            // Disable the exact maps and the curated supplement. Even the
            // familiar «врятли» must now be a genuine review-only candidate.
            options
                .rule_filter
                .include_rule_ids
                .insert(RuleId::new(RULE).unwrap());
        }
        let check = |text: &str| checker.check_with_options(text, &options);
        protected(&checker, &options, "ответилбы");
        protected(&checker, &options, "смлжешьли");
        protected(&checker, &options, "ответилбв");
        if !isolate {
            protected(&checker, &options, "незнаю");
        }
        for text in [
            "жалобы",
            "прешли",
            "врутли",
            "врётли",
            "мокбы",
            "врут ли",
            "врёт ли",
            "провкрилибы",
            "замктилбы",
            "предагалбы", // «прелагал» vs «предлагал»
            "предагаешьли",
            "сваришьщи",
            "смлжешьои",
            "сможешьбв",
            "ответилои",
            "сможешои",
            "скажешьди",
            "отвеиилбу",
        ] {
            let checked = check(text).unwrap();
            assert!(
                checked.issues().is_empty(),
                "{text}: {:?}",
                checked.issues()
            );
        }
        for (text, surface, replacement) in [
            ("🤔 сможешли ты", "сможешли", "сможешь ли"),
            ("он сказал: «ответилбы»", "ответилбы", "ответил бы"),
            ("Ответишьли ты", "Ответишьли", "Ответишь ли"),
            ("🙂 Смлжешьли ты", "Смлжешьли", "Сможешь ли"),
            ("он отвеиилбы быстрее", "отвеиилбы", "ответил бы"),
            ("сможешьои ты ответить?", "сможешьои", "сможешь ли"),
            ("я согласилсялы", "согласилсялы", "согласился бы"),
            ("врач ответилбв", "ответилбв", "ответил бы"),
            ("придёшьлт ты", "придёшьлт", "придёшь ли"),
            ("он спросил: «можноли»", "можноли", "можно ли"),
            ("врятли получится", "врятли", "вряд ли"),
            ("наврятли получится", "наврятли", "навряд ли"),
        ] {
            if !isolate && surface.contains("врятли") {
                continue; // legacy exact maps retain their own contract
            }
            let checked = check(text).unwrap();
            let [issue] = checked.issues() else {
                panic!("{text}: {:?}", checked.issues());
            };
            assert_eq!(issue.rule_id, RULE);
            assert_eq!(&text[issue.span.start..issue.span.end], surface);
            assert_eq!(issue.replacement.as_deref(), Some(replacement));
            let proof = issue.proof.as_ref().unwrap();
            assert!(proof.is_review_only());
            assert_eq!(
                proof.conflict().unwrap().kind,
                "productive_particle_boundary"
            );
            let automatic = apply_verified_issue_replacements(text, checked.checked_issues());
            assert_eq!(automatic.text(), text);
            let plan = apply_editor_issue_replacements(text, checked.checked_issues());
            let safe = retain_postcondition_safe_fix_closure(text, &checked, plan, check).unwrap();
            assert_eq!(safe.text(), text.replacen(surface, replacement, 1));
            assert!(check(safe.text()).unwrap().issues().is_empty());
        }
    }
}
