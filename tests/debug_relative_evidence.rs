use orthos::{
    CheckOptions, Checker, Corpus, DebugOptions, ExecutionStrategy, MorphLexicon, Profile,
};
use std::path::PathBuf;

const OBJECT: &str = "Сервер и клиент, код которых инженер проверил, работают.";
const SUBJECT: &str = "Сервер и клиент, адреса которых изменились, работают.";
const CONFLICT: &str = "Система описывает параметры, для которого новая версия работает.";
const BASIC: &str = "ru.grammar.relative_pronoun_antecedent_agreement_basic";

fn checker() -> Checker {
    let corpus = Corpus::load_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let lexicon = MorphLexicon::parse_tsv(concat!(
        "сервер\tсервер\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        "и\tи\tCONJ\tindecl\n",
        "клиент\tклиент\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        "код\tкод\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        "код\tкод\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n",
        "адреса\tадрес\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n",
        "которых\tкоторый\tADJ\tnumber=plur|case=gen|adj_form=full\n",
        "которых\tкоторый\tADJ\tnumber=plur|case=acc|animacy=anim|adj_form=full\n",
        "инженер\tинженер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        "проверил\tпроверить\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|tran\n",
        "изменились\tизмениться\tVERB\tnumber=plur|tense=past|verb_form=finite|intr\n",
        "работают\tработать\tVERB\tnumber=plur|person=3|verb_form=finite|intr\n",
        "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        "описывает\tописывать\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite|tran\n",
        "параметры\tпараметр\tNOUN\tgender=masc|number=plur|case=nom|animacy=inan\n",
        "параметры\tпараметр\tNOUN\tgender=masc|number=plur|case=acc|animacy=inan\n",
        "для\tдля\tPREP\tindecl\n",
        "которого\tкоторый\tADJ\tgender=masc|number=sing|case=gen|adj_form=full\n",
        "новая\tновый\tADJ\tgender=fem|number=sing|case=nom|adj_form=full\n",
        "версия\tверсия\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        "работает\tработать\tVERB\tnumber=sing|person=3|tense=pres|verb_form=finite|intr\n",
    ));
    Checker::with_morph_lexicon(corpus, lexicon)
}

fn options() -> CheckOptions {
    let mut opts = CheckOptions::default();
    opts.rule_filter.profile = Profile::Strict;
    opts.debug = DebugOptions::enabled();
    opts.debug.include_language_model = false;
    opts.debug.include_morphology = false;
    opts
}

#[test]
fn reports_and_proofs_do_not_depend_on_whether_relative_evidence_is_requested() {
    let checker = checker();
    let text = format!("{OBJECT} {CONFLICT} {SUBJECT}");
    let mut opts = options();
    let serial = checker.check_with_options(&text, &opts).unwrap();
    let issue = serial
        .issues()
        .iter()
        .find(|issue| issue.rule_id == BASIC)
        .unwrap();
    assert!(issue.replacement.is_none());
    assert_eq!(
        issue.proof.as_ref().unwrap().conflict().unwrap().kind,
        "RelativePronounAntecedentAlternatives"
    );
    opts.execution_strategy = ExecutionStrategy::DeterministicParallel;
    let parallel = checker.check_with_options(&text, &opts).unwrap();
    assert_eq!(serial.issues(), parallel.issues());

    opts.debug.include_fact_store = false;
    let reduced = checker.check_with_options(&text, &opts).unwrap();
    assert!(
        reduced
            .debug
            .as_ref()
            .unwrap()
            .analysis
            .fact_store
            .is_none()
    );
    assert_eq!(serial.issues(), reduced.issues());

    opts.debug = DebugOptions::default();
    let plain = checker.check_with_options(&text, &opts).unwrap();
    assert!(plain.debug.is_none());
    assert_eq!(serial.issues(), plain.issues());
}
