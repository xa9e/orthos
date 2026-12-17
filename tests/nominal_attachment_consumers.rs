use orthos::{CheckOptions, Checker, Corpus, Issue, MorphLexicon, Profile};
use std::path::PathBuf;

const PART: &str = "ru.grammar.participle_agreement";
const REL: &str = "ru.grammar.relative_pronoun_antecedent_agreement_basic";
const CASE: &str = "ru.grammar.relative_pronoun_case_role_basic";
const PREP_CASE: &str = "ru.grammar.relative_pronoun_case_role_expanded";
const FRONTED: &str = "ru.grammar.relative_pronoun_antecedent_agreement_expanded";

fn checker() -> Checker {
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let lexicon = MorphLexicon::parse_tsv(concat!(
        "основной\tосновной\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "резервный\tрезервный\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "новый\tновый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "надёжный\tнадёжный\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "или\tили\tCONJ\tindecl\n",
        "и\tи\tCONJ\tindecl\n",
        "код\tкод\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n",
        "инженер\tинженер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        "проверил\tпроверить\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|tran\n",
        "проверила\tпроверить\tVERB\tgender=fem|number=sing|tense=past|verb_form=finite|tran\n",
        "новая\tновый\tADJ\tgender=fem|number=sing|case=nom|adj_form=full\n",
        "сервер\tсервер\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        "клиент\tклиент\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        "которой\tкоторый\tADJ\tgender=fem|number=sing|case=gen|adj_form=full\n",
        "котором\tкоторый\tADJ\tgender=masc|number=sing|case=prep|adj_form=full\n",
        "которыми\tкоторый\tADJ\tnumber=plur|case=ins|adj_form=full\n",
        "которым\tкоторый\tADJ\tgender=masc|number=sing|case=ins|adj_form=full\n",
        "о\tо\tPREP\tindecl\n",
        "мы\tмы\tPRON\tnumber=plur|case=nom|person=1\n",
        "говорили\tговорить\tVERB\tVERB|intr|number=plur|tense=past|verb_form=finite|aspect=impf\n",
        "работает\tработать\tVERB\tnumber=sing|person=3|verb_form=finite|intr\n",
        "стабильно\tстабильно\tADVB\tindecl\n",
        "адреса\tадрес\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n",
        "которые\tкоторый\tADJ\tnumber=plur|case=nom|adj_form=full\n",
        "который\tкоторый\tADJ\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "которых\tкоторый\tADJ\tnumber=plur|case=gen|adj_form=full\n",
        "которого\tкоторый\tADJ\tgender=masc|number=sing|case=gen|adj_form=full\n",
        "изменились\tизмениться\tVERB\tnumber=plur|tense=past|verb_form=finite|intr\n",
        "работают\tработать\tVERB\tnumber=plur|person=3|verb_form=finite|intr\n",
        "работающие\tработать\tPRTF\tnumber=plur|case=nom|adj_form=full\n",
        "работающим\tработать\tPRTF\tnumber=plur|case=dat|adj_form=full\n",
        "работающий\tработать\tPRTF\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "вместе\tвместе\tADVB\tindecl\n",
    ));
    Checker::with_morph_lexicon(corpus, lexicon)
}

fn strict_issues(checker: &Checker, text: &str) -> Vec<Issue> {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    checker
        .check_with_options(text, &options)
        .unwrap()
        .into_issues()
}

fn attachments(checker: &Checker, text: &str) -> Vec<Issue> {
    strict_issues(checker, text)
        .into_iter()
        .filter(|i| matches!(i.rule_id.as_str(), PART | REL | FRONTED | CASE | PREP_CASE))
        .collect()
}

#[test]
fn coordination_licenses_the_same_plural_referent_across_constructions() {
    let checker = checker();
    for head in ["Сервер и клиент", "Основной и резервный сервер"]
    {
        for tail in [
            "которые работают вместе.",
            "адреса которых изменились, работают вместе.",
            "работающие вместе.",
            // A singular pronoun can still attach to the literal last noun.
            "адреса которого изменились, работают вместе.",
        ] {
            let text = format!("{head}, {tail}");
            let issues = attachments(&checker, &text);
            assert!(issues.is_empty(), "{text}: {issues:?}");
        }
    }
}

#[test]
fn incompatible_case_does_not_authorize_singularizing_a_possible_plural() {
    let checker = checker();
    for head in ["Сервер и клиент", "Основной и резервный сервер"]
    {
        let text = format!("{head}, работающим вместе.");
        let issues = attachments(&checker, &text);
        assert_eq!(issues.len(), 1, "{text}: {issues:?}");
        assert_eq!(issues[0].rule_id, PART);
        assert!(
            issues[0]
                .proof
                .as_ref()
                .unwrap()
                .facts()
                .iter()
                .any(|fact| { fact.key == "nominal_attachment" && fact.value == "report_only" })
        );
        assert!(issues[0].replacement.is_none(), "{text}: {issues:?}");
    }
}

#[test]
fn unique_head_still_gets_an_exact_single_repair_in_all_three_detectors() {
    let checker = checker();
    for (text, rule, repaired) in [
        (
            "Система, адреса которых изменились.",
            FRONTED,
            "Система, адреса которой изменились.",
        ),
        (
            "Сервер, которые работает.",
            REL,
            "Сервер, который работает.",
        ),
        (
            "Сервер, работающим стабильно.",
            PART,
            "Сервер, работающий стабильно.",
        ),
    ] {
        let issues = attachments(&checker, text);
        assert_eq!(issues.len(), 1, "{text}: {issues:?}");
        let issue = &issues[0];
        assert_eq!(issue.rule_id, rule);
        assert!(issue.proof.is_some());
        let mut actual = text.to_owned();
        actual.replace_range(
            issue.span.start..issue.span.end,
            issue
                .replacement
                .as_deref()
                .unwrap_or_else(|| panic!("{text}: {issue:?}")),
        );
        assert_eq!(actual, repaired);
    }
}

#[test]
fn a_modifier_list_or_paragraph_break_cannot_license_a_plural() {
    let checker = checker();
    for text in [
        "Новый и надёжный сервер, адреса которых изменились.",
        "Основной и\n\nрезервный сервер, адреса которых изменились.",
    ] {
        let issues = attachments(&checker, text);
        assert_eq!(issues.len(), 1, "{text}: {issues:?}");
        assert_eq!(issues[0].rule_id, FRONTED);
        // The syncretic oblique form does not determine one repair.
        assert!(issues[0].replacement.is_none());
    }
}

#[test]
fn correcting_case_preserves_a_licensed_plural_but_not_an_unlicensed_one() {
    let checker = checker();
    for (head, target) in [
        ("Сервер и клиент", "которых"),
        ("Основной и резервный сервер", "которых"),
        ("Резервный сервер", "котором"),
    ] {
        let text = format!("{head}, о которыми мы говорили.");
        let issues = attachments(&checker, &text);
        let cases = issues
            .iter()
            .filter(|i| matches!(i.rule_id.as_str(), CASE | PREP_CASE))
            .collect::<Vec<_>>();
        assert_eq!(cases.len(), 1, "{text}: {issues:?}");
        assert_eq!(
            cases[0].replacement.as_deref(),
            Some(target),
            "{text}: {issues:?}"
        );
        if target == "которых" {
            assert_eq!(issues.len(), 1, "{text}: {issues:?}");
        }
        let repaired = text.replace("которыми", target);
        let rechecked = attachments(&checker, &repaired);
        assert!(rechecked.is_empty(), "{repaired}: {rechecked:?}");
    }
}

#[test]
fn unresolved_coordination_can_prove_case_but_not_the_number_of_a_fix() {
    let checker = checker();
    let issues = attachments(&checker, "Сервер или клиент, о которыми мы говорили.");
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert!(matches!(issues[0].rule_id.as_str(), CASE | PREP_CASE));
    assert!(issues[0].replacement.is_none(), "{issues:?}");
}

#[test]
fn fronted_relative_is_not_a_modifier_of_the_clause_subject() {
    let checker = checker();
    let modifiers = |text: &str| {
        strict_issues(&checker, text)
            .into_iter()
            .filter(|issue| {
                matches!(
                    issue.rule_id.as_str(),
                    "ru.grammar.nominal_group_modifier_agreement_basic"
                        | "ru.grammar.nominal_modifier_agreement_expanded"
                )
            })
            .collect::<Vec<_>>()
    };
    for text in [
        "Сервер, код которого инженер проверил, работает.",
        "Основной и резервный сервер, код которых инженер проверил, работают.",
        "Сервер и клиент, код которых инженер проверил, работают.",
    ] {
        let issues = modifiers(text);
        assert!(issues.is_empty(), "{text}: {issues:?}");
    }
    // Only the relative slot belongs to the clause: the subject's own
    // genuinely incorrect adjective must still receive a diagnostic.
    let text = "Сервер, код которого новый система проверила, работает.";
    let issues = modifiers(text);
    assert!(
        issues
            .iter()
            .any(|issue| &text[issue.span.start..issue.span.end] == "новый система"),
        "{issues:?}"
    );
}
