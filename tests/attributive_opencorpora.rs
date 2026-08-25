use orthos::syntax::{AgreementGraphEdgeKind, LinguisticFactStore};
use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn opencorpora_for(forms: &[&str]) -> MorphLexicon {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let forms = forms
        .iter()
        .map(|value| (*value).to_owned())
        .collect::<BTreeSet<_>>();
    MorphLexicon::load_cache_for_forms(root.join("data/lexicon/opencorpora.bincache"), &forms)
        .expect("OpenCorpora cache loads")
}

#[test]
fn opencorpora_animacy_distinguishes_masculine_accusative_modifier_conflict() {
    let morph = opencorpora_for(&["здорового", "демократизм"]);
    let facts = LinguisticFactStore::new("Здорового демократизм", &morph);
    let edges = facts
        .agreement_graph()
        .edges()
        .iter()
        .filter(|edge| edge.kind == AgreementGraphEdgeKind::ModifierHead)
        .collect::<Vec<_>>();
    assert!(
        !edges.is_empty(),
        "modifier-head edge must exist: {edges:?}"
    );
    assert!(
        edges.iter().any(|edge| edge.is_conflict()),
        "known animate adjective vs inanimate noun accusative must conflict: {edges:?}"
    );

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = opencorpora_for(&["здорового", "здоровый", "демократизм"]);
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    let issues = checker
        .check_with_options("Здорового демократизм", &options)
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.nominal_group_modifier_agreement_basic")
        .unwrap_or_else(|| panic!("animacy conflict must reach detector: {issues:?}"));
    assert_eq!(issue.replacement.as_deref(), Some("Здоровый демократизм"));
}

#[test]
fn opencorpora_pronominal_modifier_conflict_reaches_strict_detector() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let forms = [
        "этот",
        "этого",
        "русского",
        "ветерана",
        "упустили",
        "вы",
        "что",
    ];
    let facts_morph = opencorpora_for(&forms);
    let facts = LinguisticFactStore::new("Вы что, упустили этот русского ветерана?", &facts_morph);
    let modifier_edges = facts
        .agreement_graph()
        .edges()
        .iter()
        .filter(|edge| edge.kind == AgreementGraphEdgeKind::ModifierHead)
        .collect::<Vec<_>>();
    assert!(
        modifier_edges.iter().any(|edge| edge.is_conflict()),
        "typed modifier-head conflict must exist before detector policy: {modifier_edges:#?}"
    );

    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = opencorpora_for(&forms);
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    let issues = checker
        .check_with_options("Вы что, упустили этот русского ветерана?", &options)
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.nominal_group_modifier_agreement_basic")
        .unwrap_or_else(|| {
            panic!("typed modifier-head conflict must reach strict detector: {issues:?}")
        });
    assert_eq!(
        issue.replacement.as_deref(),
        Some("этого русского ветерана")
    );
}

#[test]
fn opencorpora_correct_pronominal_modifier_groups_remain_clean() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = opencorpora_for(&[
        "этот",
        "этого",
        "русский",
        "русского",
        "ветеран",
        "ветерана",
        "пришёл",
        "моя",
        "машина",
        "стоит",
        "весь",
        "проект",
        "готов",
        "не",
        "видел",
        "упустили",
    ]);
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    for text in [
        "Этот русский ветеран пришёл.",
        "Моя машина стоит.",
        "Весь проект готов.",
        "Этот русского ветерана не видел.",
        "Упустили этого русского ветерана.",
    ] {
        let issues = checker
            .check_with_options(text, &options)
            .expect("checker succeeds")
            .into_issues();
        assert!(
            issues
                .iter()
                .all(|issue| issue.rule_id != "ru.grammar.nominal_group_modifier_agreement_basic"),
            "correct pronominal modifier group must stay clean for {text}: {issues:?}"
        );
    }
}

#[test]
fn opencorpora_preposition_locked_modifier_head_conflicts_reach_detector() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = opencorpora_for(&[
        "под",
        "каждый",
        "кустом",
        "рай",
        "с",
        "этой",
        "минут",
        "у",
        "вас",
        "кличка",
        "полипов",
        "каждым",
        "инженером",
        "работал",
        "мастер",
    ]);
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;

    for (text, expected_replacement) in [
        ("Под каждый кустом рай.", "каждым кустом"),
        ("С этой минут у вас кличка Полипов.", "этих минут"),
    ] {
        let issues = checker
            .check_with_options(text, &options)
            .expect("checker succeeds")
            .into_issues();
        let issue = issues
            .iter()
            .find(|issue| issue.rule_id == "ru.grammar.nominal_group_modifier_agreement_basic")
            .unwrap_or_else(|| {
                panic!(
                    "preposition-locked modifier conflict must be reported for {text}: {issues:?}"
                )
            });
        assert_eq!(
            issue.replacement.as_deref(),
            Some(expected_replacement),
            "{text}"
        );
    }

    for text in [
        "Под каждым кустом рай.",
        "С этой минуты у вас кличка Полипов.",
        "С каждым инженером работал мастер.",
    ] {
        let issues = checker
            .check_with_options(text, &options)
            .expect("checker succeeds")
            .into_issues();
        assert!(
            issues
                .iter()
                .all(|issue| issue.rule_id != "ru.grammar.nominal_group_modifier_agreement_basic"),
            "correct prepositional nominal group must stay clean for {text}: {issues:?}"
        );
    }
}

#[test]
fn opencorpora_postpredicate_pronominal_homonym_is_role_locked() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = opencorpora_for(&[
        "жена",
        "сейчас",
        "поняла",
        "же",
        "мою",
        "моё",
        "замечание",
        "машину",
    ]);
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;

    let issues = checker
        .check_with_options("Жена сейчас поняла же мою замечание.", &options)
        .expect("checker succeeds")
        .into_issues();
    let issue = issues
        .iter()
        .find(|issue| issue.rule_id == "ru.grammar.nominal_group_modifier_agreement_basic")
        .unwrap_or_else(|| {
            panic!("postpredicate pronominal modifier conflict must be reported: {issues:?}")
        });
    assert_eq!(issue.replacement.as_deref(), Some("моё замечание"));

    for text in [
        "Жена сейчас поняла же моё замечание.",
        "Жена сейчас поняла же мою машину.",
        "Мою замечание.",
    ] {
        let issues = checker
            .check_with_options(text, &options)
            .expect("checker succeeds")
            .into_issues();
        assert!(
            issues
                .iter()
                .all(|issue| issue.rule_id != "ru.grammar.nominal_group_modifier_agreement_basic"),
            "unlicensed or correct group must stay clean for {text}: {issues:?}"
        );
    }
}
