//! The positive path runs only with the full OpenCorpora cache and both indexes:
//! ORTHOS_TEST_PRODUCTION_CACHE=... cargo test --test negated_verb_review -- --include-ignored
use orthos::{
    CheckOptions, Checker, Corpus, MorphAnalyzer, MorphLexicon, Profile, RuleId,
    apply_editor_issue_replacements, apply_verified_issue_replacements,
    morph::IndexedMorphAnalyzer, retain_postcondition_safe_fix_closure,
};

const RULE: &str = "ru.orthography.ne_with_common_verbs";

fn chat() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Chat;
    options
}

#[test]
fn a_partial_lexicon_cannot_prove_absence_of_a_competing_word() {
    // Correct 2sg readings, even with matching source IDs, cannot establish
    // that «недосыпаешь» is absent from a full dictionary.
    let partial = MorphLexicon::parse_tsv(
        "ты\tты\tNPRO\t2per|nomn|sing\t\t\topencorpora\n\
         досыпаешь\tдосыпать\tVERB\t2per|indc|pres|sing\t\t\topencorpora\n\
         отвечаешь\tотвечать\tVERB\t2per|indc|pres|sing\t\t\topencorpora\n",
    );
    assert!(!partial.has_large_opencorpora());
    assert_eq!(partial.analyze("досыпаешь").len(), 1);
    let checker = Checker::with_morph_lexicon(Corpus::load_embedded().unwrap(), partial);
    for text in ["ты недосыпаеш", "ты неотвечаеш"] {
        let checked = checker.check_with_options(text, &chat()).unwrap();
        assert!(
            !checked.issues().iter().any(|i| i.rule_id == RULE),
            "{text}"
        );
    }
}

fn production(include_supplement: bool) -> Checker {
    let path = std::env::var_os("ORTHOS_TEST_PRODUCTION_CACHE").expect("full cache path");
    // One slot forces eviction during a single composition.
    let morph = IndexedMorphAnalyzer::open(path, include_supplement, 1).unwrap();
    assert!(morph.has_large_opencorpora());
    Checker::with_morph_analyzer(Corpus::load_embedded().unwrap(), morph)
}

#[test]
#[ignore = "requires verified production morphology; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn two_operations_require_one_reviewed_span_and_never_grant_automatic_authority() {
    for include_supplement in [false, true] {
        let checker = production(include_supplement);
        let options = chat();
        let check = |text: &str| checker.check_with_options(text, &options);
        for (text, surface, replacement) in [
            ("🤔 ты неотвечаеш на звонки", "неотвечаеш", "не отвечаешь"),
            ("почему ты непередаеш данные", "непередаеш", "не передаешь"),
            ("ТЫ НЕСОГЛАШАЕШСЯ", "НЕСОГЛАШАЕШСЯ", "НЕ СОГЛАШАЕШЬСЯ"),
            ("ты незнаеш", "незнаеш", "не знаешь"),
            ("ты неперезвониш", "неперезвониш", "не перезвонишь"),
            ("ты невстретишся", "невстретишся", "не встретишься"),
            ("ты неберёш", "неберёш", "не берёшь"),
            ("ты небереш", "небереш", "не берешь"),
        ] {
            let checked = check(text).unwrap();
            let [issue] = checked.issues() else {
                panic!("unexpected diagnostics for {text}: {:?}", checked.issues());
            };
            assert_eq!(issue.rule_id, RULE);
            assert_eq!(&text[issue.span.start..issue.span.end], surface);
            assert_eq!(issue.replacement.as_deref(), Some(replacement));
            let proof = issue.proof.as_ref().unwrap();
            assert!(proof.is_review_only());
            assert!(!proof.is_actionable());
            let automatic = apply_verified_issue_replacements(text, checked.checked_issues());
            assert_eq!(automatic.text(), text);
            let review = apply_editor_issue_replacements(text, checked.checked_issues());
            let safe =
                retain_postcondition_safe_fix_closure(text, &checked, review, check).unwrap();
            assert_eq!(safe.text(), text.replacen(surface, replacement, 1));
            assert_eq!((safe.stage_count(), safe.applied_count()), (1, 1));
            assert!(check(safe.text()).unwrap().issues().is_empty());
        }
        // The ordinary space-only detector is still trusted even if the
        // review-only sibling fired on the same document under the same ID.
        let text = "ты неотвечаеш, а я неперезвонил";
        let checked = check(text).unwrap();
        assert_eq!(checked.issues().len(), 2);
        let automatic = apply_verified_issue_replacements(text, checked.checked_issues());
        assert_eq!(automatic.text(), "ты неотвечаеш, а я не перезвонил");
        let review = apply_editor_issue_replacements(text, checked.checked_issues());
        let safe = retain_postcondition_safe_fix_closure(text, &checked, review, check).unwrap();
        assert_eq!(safe.text(), "ты не отвечаешь, а я не перезвонил");
    }
}

#[test]
#[ignore = "requires verified production morphology; set ORTHOS_TEST_PRODUCTION_CACHE"]
fn keep_known_wholes_repaired_wholes_opaque_spans_and_unproven_subjects() {
    let checker = production(false);
    let mut options = chat();
    options
        .rule_filter
        .include_rule_ids
        .insert(RuleId::new(RULE).unwrap());
    for text in [
        "ты недосыпаешь",
        "ты недосыпаеш",
        "ты недооцениваеш",
        "ты недоедаеш",
        "ты ненавидиш",
        "ты недоумеваеш",
        "ты несёш",
        "ты не отвечаешь",
        "немой фильм",
        "непроверенные документы",
        "это небыли",
        "неотвечаеш",
        "я неотвечаеш",
        "вы неотвечаеш",
        "ты и она неотвечаеш",
        "ты, неотвечаеш",
        "ты\nнеотвечаеш",
        "ты\u{2028}неотвечаеш",
        "ты неотвёчаеш",
        "ты неотвечАеш",
        "ты нечтоделаеш",
        "ты невидеш",
        "ты неотвечаеш.txt",
        "ты неотвечаеш.пдф",
        "user.ты неотвечаеш",
        "ты неотвечаеш_1",
        "@ты неотвечаеш",
        "ты #неотвечаеш",
        "ты неотвечаеш@example.org",
        "`ты неотвечаеш`",
        "a=\"ты неотвечаеш\"",
        "в выражении «ты неотвечаеш» ошибка",
        "слово «ты неотвечаеш»",
    ] {
        let checked = checker.check_with_options(text, &options).unwrap();
        assert!(
            checked.issues().is_empty(),
            "{text}: {:?}",
            checked.issues()
        );
    }
}
