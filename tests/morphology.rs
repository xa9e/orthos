use orthos::{
    AdjectiveForm, AgreementFeatureKind, AmbiguityPolicy, Case, CheckOptions, Checker, Corpus,
    DictionaryImporter, Gender, Grammeme, MorphCompatibility, MorphFeatures, MorphLexicon, Number,
    NumeralGovernmentClass, OpenCorporaCsvDictionaryImporter, OpenCorporaXmlDictionaryImporter,
    PartOfSpeech, PrepositionGovernment, PrepositionGovernmentRegistry,
    ProjectTsvDictionaryImporter, PymorphyExportDictionaryImporter, StressAvailability,
    StressTsvImporter, UnknownTokenBehavior, animacy_aware_accusative_compatibility,
    can_agree_as_adj_noun, case_compatibility, confidently_reject_adj_noun_agreement,
    gender_compatibility, number_compatibility, numeral_government_class,
    numeral_government_compatibility, numeral_noun_agreement_check,
    subject_predicate_agreement_check, subject_predicate_compatibility,
};
use pretty_assertions::assert_eq;
use std::{fs, path::PathBuf};

fn corpus() -> Corpus {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    Corpus::load_dir(root.join("rules")).expect("corpus loads")
}

fn lexicon(tsv: &str) -> MorphLexicon {
    MorphLexicon::parse_tsv(tsv)
}

fn morph_fixture(name: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(root.join("testdata/fixtures/morph").join(name))
        .expect("morph fixture reads")
}

// Morphology tests are sharded by subsystem while sharing fixture helpers.

include!("morphology/lexicon_and_agreement.rs");
include!("morphology/agreement_and_features.rs");
include!("morphology/project_import_and_derivation.rs");
include!("morphology/importers_and_compatibility.rs");

#[test]
fn cardinal_and_relative_paradigms_keep_real_case_ambiguity() {
    use orthos::Animacy;
    let demo = MorphLexicon::demo();
    let cases = |form: &str| {
        demo.analyze(form)
            .into_iter()
            .filter_map(|analysis| analysis.features.case)
            .collect::<std::collections::BTreeSet<_>>()
    };
    for form in [
        "пять",
        "десять",
        "двадцать",
        "одиннадцать",
        "сто",
        "которое",
        "которые",
    ] {
        assert!(cases(form).contains(&Case::Nominative), "{form}");
        assert!(cases(form).contains(&Case::Accusative), "{form}");
    }
    for form in ["двух", "трёх", "четырёх", "которых"] {
        assert!(cases(form).contains(&Case::Genitive), "{form}");
        assert!(cases(form).contains(&Case::Prepositional), "{form}");
        assert!(
            demo.analyze(form)
                .iter()
                .any(|a| a.features.case == Some(Case::Accusative)
                    && a.features.animacy == Some(Animacy::Animate)),
            "{form}"
        );
    }
    for form in ["пяти", "десяти"] {
        for case in [Case::Genitive, Case::Dative, Case::Prepositional] {
            assert!(cases(form).contains(&case), "{form} {case:?}");
        }
    }
    assert!(
        demo.analyze("которые")
            .iter()
            .any(|a| a.features.case == Some(Case::Accusative)
                && a.features.animacy == Some(Animacy::Inanimate))
    );
    let core = MorphLexicon::technical_project_supplement();
    for form in ["пять", "десять"] {
        assert!(
            core.analyze(form)
                .iter()
                .any(|a| a.features.case == Some(Case::Accusative)),
            "{form}"
        );
    }
}
