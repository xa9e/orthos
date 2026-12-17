//! A nested relative must own its clause slot before a repair can be
//! proposed. Exercise the actual rule corpus, proof and fix pipeline.
use orthos::{
    CheckOptions, Checker, Corpus, DiagnosticProofKind, MorphLexicon, Profile,
    apply_verified_issue_replacements, retain_postcondition_safe_fix_closure,
};
use std::path::Path;

const FRONTED: &str = "ru.grammar.relative_pronoun_antecedent_agreement_expanded";

fn checker() -> Checker {
    let corpus = Corpus::load_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let morph = MorphLexicon::parse_tsv(concat!(
        "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        "сервер\tсервер\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        "модуль\tмодуль\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        "и\tи\tCONJ\tindecl\n",
        "код\tкод\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        "код\tкод\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n",
        "инженер\tинженер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        "проверил\tпроверить\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|tran\n",
        "работает\tработать\tVERB\tnumber=sing|person=3|verb_form=finite|intr\n",
        "работают\tработать\tVERB\tnumber=plur|person=3|verb_form=finite|intr\n",
        "которой\tкоторый\tADJF\tgender=fem|number=sing|case=gen|adj_form=full\n",
        "которую\tкоторый\tADJF\tgender=fem|number=sing|case=acc|adj_form=full\n",
        "которого\tкоторый\tADJF\tgender=masc|number=sing|case=gen|adj_form=full\n",
        "который\tкоторый\tADJF\tgender=masc|number=sing|case=nom|adj_form=full\n",
        "котором\tкоторый\tADJF\tgender=masc|number=sing|case=prep|adj_form=full\n",
        "которых\tкоторый\tADJF\tnumber=plur|case=gen|adj_form=full\n",
    ));
    Checker::with_morph_lexicon(corpus, morph)
}

#[test]
fn a_proven_fronted_object_selects_genitive_not_an_accusative_repair() {
    let checker = checker();
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    let check = |text: &str| checker.check_with_options(text, &options);
    for (input, target) in [
        (
            "Система, код которого инженер проверил, работает.",
            "Система, код которой инженер проверил, работает.",
        ),
        (
            "Сервер, код которых инженер проверил, работает.",
            "Сервер, код которого инженер проверил, работает.",
        ),
    ] {
        let result = check(input).unwrap();
        let [issue] = result.issues() else {
            panic!("{input}: {:?}", result.issues())
        };
        assert_eq!(issue.rule_id, FRONTED);
        let proof = issue.proof.as_ref().unwrap();
        assert_eq!(proof.kind(), DiagnosticProofKind::AgreementConflict);
        for (key, value, word) in [
            ("fronted_nominal_role", "direct_object", "код"),
            ("relative_predicate", "проверил", "проверил"),
        ] {
            let fact = proof.facts().iter().find(|f| f.key == key).unwrap();
            assert_eq!(fact.value, value);
            let span = fact.span.unwrap();
            assert_eq!(&input[span.start..span.end], word);
        }
        let plan = apply_verified_issue_replacements(input, result.checked_issues());
        let fixed = retain_postcondition_safe_fix_closure(input, &result, plan, check).unwrap();
        assert_eq!(fixed.text(), target);
        assert_eq!(fixed.applied_count(), 1);
        assert!(check(fixed.text()).unwrap().issues().is_empty());
    }
}

#[test]
fn fronted_role_does_not_choose_between_lexical_and_group_antecedents() {
    let checker = checker();
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    for relative in ["которого", "которых", "которой"] {
        let input = format!("Сервер и модуль, код {relative} инженер проверил, работают.");
        let result = checker.check_with_options(&input, &options).unwrap();
        if relative == "которой" {
            let [issue] = result.issues() else {
                panic!("{input}: {:?}", result.issues())
            };
            assert_eq!(issue.rule_id, FRONTED);
            assert!(issue.replacement.is_none());
            assert!(
                issue
                    .proof
                    .as_ref()
                    .unwrap()
                    .facts()
                    .iter()
                    .any(|f| f.key == "nominal_attachment" && f.value == "report_only")
            );
        } else {
            assert!(result.issues().is_empty(), "{input}: {:?}", result.issues());
        }
        let plan = apply_verified_issue_replacements(&input, result.checked_issues());
        assert_eq!(plan.text(), input);
    }
}

#[test]
fn missing_front_or_predicate_morphology_never_authorizes_edits() {
    let checker = checker();
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    for input in [
        "Система, прошивка которого хранится, работает.",
        "Система, код которого хранится, работает.",
    ] {
        let result = checker.check_with_options(input, &options).unwrap();
        let issue = result
            .issues()
            .iter()
            .find(|i| i.rule_id == FRONTED)
            .expect(input);
        assert!(issue.replacement.is_none());
        assert!(!issue.proof.as_ref().unwrap().is_actionable());
        assert_eq!(
            apply_verified_issue_replacements(input, result.checked_issues()).text(),
            input
        );
    }
}

#[test]
fn a_nested_preposition_owns_the_relative_but_not_the_subject_modifier() {
    let corpus = Corpus::load_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let checker = Checker::new(corpus);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    for subject in ["инженер", "новый инженер", "новая инженер"] {
        let input = format!("Система, отчёт о которой {subject} проверил, обновилась.");
        let result = checker.check_with_options(&input, &options).unwrap();
        let plan = apply_verified_issue_replacements(&input, result.checked_issues());
        if subject == "новая инженер" {
            let [issue] = result.issues() else {
                panic!("{input}: {:?}", result.issues())
            };
            assert_eq!(&input[issue.span.start..issue.span.end], subject);
            assert_eq!(plan.text(), input.replace(subject, "новый инженер"));
        } else {
            assert!(result.issues().is_empty(), "{input}: {:?}", result.issues());
            assert_eq!(plan.text(), input);
        }
    }
}
