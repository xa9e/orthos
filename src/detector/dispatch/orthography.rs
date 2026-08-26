detector_runner!(
    CliticHyphenMissingRunner,
    "clitic_hyphen_missing",
    [Capability::Tokenization, Capability::WordFormation],
    "Model-backed detector for missing hyphens with Russian clitics.",
    |rule, ctx| Detector::CliticHyphenMissing { group, message } => {
        clitic_hyphen_missing_detector(rule, ctx, group, message)
    }
);

detector_runner!(
    NegatedVerbSpacingBasicRunner,
    "negated_verb_spacing_basic",
    [Capability::Tokenization, Capability::Morphology],
    "Morphology-backed detector for missing space between не and verbal forms.",
    |rule, ctx| Detector::NegatedVerbSpacingBasic { message } => {
        negated_verb_spacing_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    NegatedParticipleDependentWordBasicRunner,
    "negated_participle_dependent_word_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Morphology-backed detector for fused не with a full participle that has a proven dependent phrase.",
    |rule, ctx| Detector::NegatedParticipleDependentWordBasic { message } => {
        negated_participle_dependent_word_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    NegatedParticiplePreposedDependencyExpandedRunner,
    "negated_participle_preposed_dependency_expanded",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Complementary detector for fused не with a full participle whose proven dependency precedes the participle.",
    |rule, ctx| Detector::NegatedParticiplePreposedDependencyExpanded { message } => {
        negated_participle_preposed_dependency_expanded_detector(rule, ctx, message)
    }
);

detector_runner!(
    NegatedShortParticipleBasicRunner,
    "negated_short_participle_basic",
    [Capability::Tokenization, Capability::Morphology],
    "Morphology-backed detector for fused не with a proven short passive participle.",
    |rule, ctx| Detector::NegatedShortParticipleBasic { message } => {
        negated_short_participle_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    NegatedShortParticipleExpandedRunner,
    "negated_short_participle_expanded",
    [Capability::Tokenization, Capability::Morphology],
    "Complementary detector for a fused form itself proven to be a short passive participle.",
    |rule, ctx| Detector::NegatedShortParticipleExpanded { message } => {
        negated_short_participle_expanded_detector(rule, ctx, message)
    }
);

detector_runner!(
    ShortParticipleSingleNBasicRunner,
    "short_participle_single_n_basic",
    [Capability::Tokenization, Capability::Morphology],
    "Morphology-backed detector for doubled н in a proven short passive participle candidate.",
    |rule, ctx| Detector::ShortParticipleSingleNBasic { message } => {
        short_participle_single_n_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    FullParticipleDoubleNBasicRunner,
    "full_participle_double_n_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Conservative N-to-NN correction for proven full passive participles and an exact lexical safe list.",
    |rule, ctx| Detector::FullParticipleDoubleNBasic { safe_replacements, message } => {
        full_participle_double_n_basic_detector(rule, ctx, safe_replacements, message)
    }
);

detector_runner!(
    NeOppositionBasicRunner,
    "ne_opposition_basic",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Lemma- and POS-backed detector for fused не in a curated а-opposition pair.",
    |rule, ctx| Detector::NeOppositionBasic { oppositions, message } => {
        ne_opposition_basic_detector(rule, ctx, oppositions, message)
    }
);

detector_runner!(
    NeParticipleOppositionExpandedRunner,
    "ne_participle_opposition_expanded",
    [Capability::Tokenization, Capability::Morphology, Capability::Syntax],
    "Full-participle opposition detector restricted to curated verbal lemma pairs and an agreeing noun head.",
    |rule, ctx| Detector::NeParticipleOppositionExpanded { oppositions, message } => {
        ne_participle_opposition_expanded_detector(rule, ctx, oppositions, message)
    }
);

detector_runner!(
    TechnicalCompoundHyphenMissingRunner,
    "technical_compound_hyphen_missing",
    [Capability::Tokenization, Capability::WordFormation],
    "Whitelist-backed detector for missing hyphens in technical Russian compounds.",
    |rule, ctx| Detector::TechnicalCompoundHyphenMissing { prefixes, heads, message } => {
        technical_compound_hyphen_missing_detector(rule, ctx, prefixes, heads, message)
    }
);

detector_runner!(
    TakiParticleHyphenBasicRunner,
    "taki_particle_hyphen_basic",
    [Capability::Tokenization, Capability::Morphology],
    "POS-aware detector for missing hyphen before postpositive таки.",
    |rule, ctx| Detector::TakiParticleHyphenBasic { message } => {
        taki_particle_hyphen_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    ImperativeKaHyphenBasicRunner,
    "imperative_ka_hyphen_basic",
    [Capability::Tokenization, Capability::Morphology],
    "Morphology-backed detector for missing hyphen before postpositive -ка.",
    |rule, ctx| Detector::ImperativeKaHyphenBasic { message } => {
        imperative_ka_hyphen_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    PostpositiveDeHyphenBasicRunner,
    "postpositive_de_hyphen_basic",
    [Capability::Tokenization, Capability::Morphology],
    "Morphology-backed detector for separate postpositive particle -де with proper-name blockers.",
    |rule, ctx| Detector::PostpositiveDeHyphenBasic { message } => {
        postpositive_de_hyphen_basic_detector(rule, ctx, message)
    }
);

detector_runner!(
    CyrillicLexiconTypoBasicRunner,
    "cyrillic_lexicon_typo_basic",
    [Capability::Tokenization, Capability::Morphology],
    "Unique one-edit Cyrillic spelling candidate backed by the active morphology lexicon.",
    |rule, ctx| Detector::CyrillicLexiconTypoBasic { message } => {
        cyrillic_lexicon_typo_basic_detector(rule, ctx, message)
    }
);


detector_runner!(
    CyrillicSingleSubstitutionRunner,
    "cyrillic_single_substitution",
    [Capability::Tokenization, Capability::Morphology],
    "Bounded Cyrillic single-substitution detector backed by active morphology evidence.",
    |rule, ctx| Detector::CyrillicSingleSubstitution { message } => {
        cyrillic_single_substitution_detector(rule, ctx, message)
    }
);

detector_runner!(
    SibilantOYoAdjectiveFamilyRunner,
    "sibilant_o_yo_adjective_family",
    [
        Capability::Tokenization,
        Capability::Lexicon,
        Capability::Morphology,
        Capability::WordFormation,
    ],
    "Lexical-family detector for erroneous о in reviewed adjective stems with normative ё after a sibilant.",
    |rule, ctx| Detector::SibilantOYoAdjectiveFamily { families, endings, message } => {
        sibilant_o_yo_adjective_family_detector(rule, ctx, families, endings, message)
    }
);
