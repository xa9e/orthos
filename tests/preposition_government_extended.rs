use orthos::{CheckOptions, Checker, Corpus, DiagnosticProofKind, MorphLexicon, Profile};
use pretty_assertions::assert_eq;
use std::path::PathBuf;

fn checker() -> Checker {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let corpus = Corpus::load_dir(root.join("rules")).expect("corpus loads");
    let morph = MorphLexicon::parse_tsv(
        "другом\tдруг\tNOUN\tgender=masc|number=sing|case=ins|animacy=anim\n\
         друга\tдруг\tNOUN\tgender=masc|number=sing|case=gen|animacy=anim\n\
         мной\tя\tNPRO\tnumber=sing|case=ins|person=1\n\
         мне\tя\tNPRO\tnumber=sing|case=dat|person=1\n\
         годам\tгод\tNOUN\tgender=masc|number=plur|case=dat|animacy=inan\n\
         годы\tгод\tNOUN\tgender=masc|number=plur|case=acc|animacy=inan\n\
         изображением\tизображение\tNOUN\tgender=neut|number=sing|case=ins|animacy=inan\n\
         изображения\tизображение\tNOUN\tgender=neut|number=sing|case=gen|animacy=inan\n\
         аварии\tавария\tNOUN\tgender=fem|number=sing|case=gen|animacy=inan\n\
         аварией\tавария\tNOUN\tgender=fem|number=sing|case=ins|animacy=inan\n",
    );
    Checker::with_morph_lexicon(corpus, morph)
}

fn strict_options() -> CheckOptions {
    let mut options = CheckOptions::default();
    options.rule_filter.profile = Profile::Strict;
    options
}

#[test]
fn extended_preposition_inventory_emits_typed_government_fixes() {
    for (text, replacement) in [
        ("Вместо другом.", "Вместо друга"),
        ("Ко мной.", "Ко мне"),
        ("Спустя годам.", "Спустя годы"),
        ("Поверх изображением.", "Поверх изображения"),
        ("Вследствие аварией.", "Вследствие аварии"),
    ] {
        let issues = checker()
            .check_with_options(text, &strict_options())
            .expect("checker succeeds")
            .into_issues();
        let issue = issues
            .iter()
            .find(|issue| issue.rule_id == "ru.grammar.preposition_government_basic")
            .unwrap_or_else(|| panic!("missing preposition-government issue for {text}"));
        assert_eq!(issue.replacement.as_deref(), Some(replacement), "{text}");
        assert_eq!(
            issue.proof.as_ref().expect("government proof").kind(),
            DiagnosticProofKind::GovernmentConflict,
            "{text}"
        );
    }
}

#[test]
fn extended_preposition_inventory_accepts_correct_government() {
    for text in [
        "Вместо друга.",
        "Ко мне.",
        "Спустя годы.",
        "Поверх изображения.",
        "Вследствие аварии.",
    ] {
        let issues = checker()
            .check_with_options(text, &strict_options())
            .expect("checker succeeds")
            .into_issues();
        assert!(
            issues.iter().all(|issue| {
                issue.rule_id != "ru.grammar.preposition_government_basic"
                    && issue.rule_id != "ru.grammar.preposition_nominal_group_government_basic"
            }),
            "unexpected government issue for {text}: {issues:?}"
        );
    }
}
