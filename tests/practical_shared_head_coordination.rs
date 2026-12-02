use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
use std::path::PathBuf;

const PART: &str = "ru.grammar.participle_agreement";
const REL: &str = "ru.grammar.relative_pronoun_antecedent_agreement_basic";

#[test]
fn contrastive_shared_head_can_license_plural_but_not_wrong_case() {
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let morph = MorphLexicon::parse_tsv(concat!(
        "основной\tосновной\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "резервный\tрезервный\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "новый\tновый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "дорогой\tдорогой\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "первый\tпервый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "второй\tвторой\tADJ\tgender=masc|number=sing|case=nom|adj_form=full|Anum\n",
        "второй\tвтора\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n",
        "единственный\tединственный\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "надёжный\tнадёжный\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "и\tи\tCONJ\tindecl\n",
        "в\tв\tNOUN\tnumber=plur|case=nom|animacy=inan|indecl\n",
        "в\tв\tPREP\tindecl\n",
        "кластере\tкластер\tNOUN\tgender=masc|number=sing|case=prep|animacy=inan\n",
        "перезапустился\tперезапуститься\tVERB\tnumber=sing|gender=masc|tense=past|verb_form=finite|intr\n",
        "перезапустились\tперезапуститься\tVERB\tnumber=plur|tense=past|verb_form=finite|intr\n",
        "вчера\tвчера\tADVB\tindecl\n",
        "после\tпосле\tPREP\tindecl\n",
        "истечения\tистечение\tNOUN\tnumber=sing|gender=neut|case=gen|animacy=inan\n",
        "истечения\tистечение\tNOUN\tnumber=plur|gender=neut|case=nom|animacy=inan\n",
        "таймера\tтаймер\tNOUN\tnumber=sing|gender=masc|case=gen|animacy=inan\n",
        "сервер\tсервер\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        "работающие\tработать\tPRTF\tnumber=plur|case=nom|adj_form=full\n",
        "работающим\tработать\tPRTF\tnumber=plur|case=dat|adj_form=full\n",
        "работающий\tработать\tPRTF\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "которые\tкоторый\tADJ\tnumber=plur|case=nom|adj_form=full\n",
        "который\tкоторый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "работают\tработать\tVERB\tnumber=plur|person=3|verb_form=finite|intr\n",
        "работает\tработать\tVERB\tnumber=sing|person=3|verb_form=finite|intr\n",
    ));
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    for text in [
        "Основной и резервный сервер, работающие в кластере.",
        "Резервный и основной сервер, работающие в кластере.",
        "Первый и второй сервер, работающие в кластере.",
        "Основной и резервный сервер, работающий в кластере.",
        "Основной и резервный сервер, которые работают.",
        "Основной и резервный сервер, который работает.",
    ] {
        let issues = checker
            .check_with_options(text, &options)
            .unwrap()
            .into_issues();
        assert!(
            !issues.iter().any(|i| i.rule_id == PART || i.rule_id == REL),
            "{text}: {issues:?}"
        );
    }
    const BASIC: &str = "ru.grammar.subject_predicate_agreement_basic";
    for (text, rule) in [
        ("Резервный сервер, работающие в кластере.", PART),
        (
            "Единственный и надёжный сервер, работающие в кластере.",
            PART,
        ),
        ("Основной и резервный сервер, работающим в кластере.", PART),
        ("Основной. Резервный сервер, работающие в кластере.", PART),
        (
            "Основной и\n\nрезервный сервер, работающие в кластере.",
            PART,
        ),
        ("Резервный сервер, которые работают.", REL),
    ] {
        let issues = checker
            .check_with_options(text, &options)
            .unwrap()
            .into_issues();
        assert!(
            issues.iter().any(|i| i.rule_id == rule),
            "{text}: {issues:?}"
        );
    }

    let governed_tail = "Основной и резервный сервер, работающие в кластере, перезапустился после истечения таймера.";
    let issues = checker
        .check_with_options(governed_tail, &options)
        .unwrap()
        .into_issues();
    assert!(
        issues.iter().any(|i| i.rule_id == BASIC
            && i.replacement
                .as_deref()
                .is_some_and(|r| r.ends_with("перезапустились"))),
        "{issues:?}"
    );
    let bad = "Основной и резервный сервер, работающие в кластере, перезапустился вчера.";
    let issues = checker
        .check_with_options(bad, &options)
        .unwrap()
        .into_issues();
    let issue = issues
        .iter()
        .find(|i| i.rule_id == BASIC)
        .unwrap_or_else(|| panic!("{issues:?}"));
    assert_eq!(
        format!(
            "{}{}{}",
            &bad[..issue.span.start],
            issue
                .replacement
                .as_deref()
                .expect("unique plural predicate repair"),
            &bad[issue.span.end..]
        ),
        "Основной и резервный сервер, работающие в кластере, перезапустились вчера."
    );
    assert!(!issues.iter().any(|i| i.rule_id == PART), "{issues:?}");
    for text in [
        "Основной и резервный сервер, работающие в кластере, перезапустились вчера.",
        "Основной и резервный сервер, работающий в кластере, перезапустился вчера.",
        "Основной и резервный сервер, работающие в кластере, перезапустился сервер.",
    ] {
        let issues = checker
            .check_with_options(text, &options)
            .unwrap()
            .into_issues();
        assert!(
            !issues
                .iter()
                .any(|i| i.rule_id == BASIC && i.span.start == 0),
            "{text}: {issues:?}"
        );
    }
    let issues = checker
        .check_with_options(
            "Основной и резервный сервер, работающим в кластере.",
            &options,
        )
        .unwrap()
        .into_issues();
    assert!(
        issues
            .iter()
            .filter(|i| i.rule_id == PART)
            .all(|i| i.replacement.is_none()),
        "{issues:?}"
    );
    for term in ["leader lease", "read only", "leader  lease"] {
        let wrong =
            format!("Основной и резервный сервер, работающие через {term}, перезапустился вчера.");
        let correct = wrong.replace("перезапустился", "перезапустились");
        let issues = checker
            .check_with_options(&wrong, &options)
            .unwrap()
            .into_issues();
        let issue = issues
            .iter()
            .find(|i| i.rule_id == BASIC)
            .unwrap_or_else(|| panic!("{wrong}: {issues:?}"));
        assert_eq!(&wrong[issue.span.start..issue.span.end], "перезапустился");
        assert_eq!(issue.replacement.as_deref(), Some("перезапустились"));
        assert_eq!(
            format!(
                "{}{}{}",
                &wrong[..issue.span.start],
                issue.replacement.as_deref().unwrap(),
                &wrong[issue.span.end..]
            ),
            correct
        );
        let proof = issue.proof.as_ref().unwrap();
        assert!(
            proof
                .facts()
                .iter()
                .any(|f| f.key == "contrastive_shared_head")
        );
        assert!(
            checker
                .check_with_options(&correct, &options)
                .unwrap()
                .into_issues()
                .iter()
                .all(|i| i.rule_id != BASIC)
        );
    }
    for term in [
        "`leader lease`",
        "https://example.org/lease",
        "leader/lease",
        "leader, lease",
    ] {
        let text =
            format!("Основной и резервный сервер, работающие через {term}, перезапустился вчера.");
        let issues = checker
            .check_with_options(&text, &options)
            .unwrap()
            .into_issues();
        assert!(
            !issues.iter().any(|i| i.rule_id == BASIC
                && i.proof
                    .as_ref()
                    .is_some_and(|p| p.facts().iter().any(|f| f.key == "contrastive_shared_head"))),
            "{text}: {issues:?}"
        );
    }
}
