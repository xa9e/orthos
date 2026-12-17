use orthos::syntax::{GovernmentFrameSource, LinguisticFactStore, SuppressionReason};
use orthos::{CheckOptions, Checker, Corpus, MorphLexicon, Profile};
use std::path::Path;

const TEXT: &str = "Система, код которой проверил инженер, запустилась.";
const RULE: &str = "ru.grammar.verb_government_basic";

fn lexicon() -> MorphLexicon {
    MorphLexicon::parse_tsv(concat!(
        "система\tсистема\tNOUN\tgender=fem|number=sing|case=nom|animacy=inan\n",
        "код\tкод\tNOUN\tgender=masc|number=sing|case=nom|animacy=inan\n",
        "код\tкод\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n",
        "инженер\tинженер\tNOUN\tgender=masc|number=sing|case=nom|animacy=anim\n",
        "инженера\tинженер\tNOUN\tgender=masc|number=sing|case=acc|animacy=anim\n",
        "которой\tкоторый\tADJ\tgender=fem|number=sing|case=gen|adj_form=full\n",
        "которой\tкоторый\tADJ\tgender=fem|number=sing|case=dat|adj_form=full\n",
        "проверил\tпроверить\tVERB\tgender=masc|number=sing|tense=past|verb_form=finite|tran\n",
        "запустилась\tзапуститься\tVERB\tgender=fem|number=sing|tense=past|verb_form=finite|intr\n",
        "проекту\tпроект\tNOUN\tgender=masc|number=sing|case=dat|animacy=inan\n",
        "проект\tпроект\tNOUN\tgender=masc|number=sing|case=acc|animacy=inan\n",
    ))
}

#[test]
fn fronted_object_proof_protects_the_postposed_subject_from_case_repair() {
    let morph = lexicon();
    let facts = LinguisticFactStore::new(TEXT, &morph);
    let blocked = facts.government_frames().iter().find(|frame| {
        frame.source == GovernmentFrameSource::VerbValencySeed
            && frame.governor.token.text == "проверил"
            && frame.dependent.token.text == "инженер"
    });
    let blocked = blocked.expect("keep original frame as blocked evidence");
    assert!(
        blocked
            .blockers
            .contains(&SuppressionReason::CompetingSubjectRole),
        "{blocked:?}"
    );
    assert!(!blocked.is_conflict());

    let corpus = Corpus::load_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("rules")).unwrap();
    let checker = Checker::with_morph_lexicon(corpus, morph);
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    for (text, should_report) in [(TEXT, false), ("Инженер проверил проекту.", true)]
    {
        let issues = checker
            .check_with_options(text, &options)
            .unwrap()
            .into_issues();
        assert_eq!(
            issues.iter().any(|issue| issue.rule_id == RULE),
            should_report,
            "{text}: {issues:?}"
        );
    }
}
