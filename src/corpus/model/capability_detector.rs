impl fmt::Display for Capability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Tokenization => "tokenization",
            Self::SentenceBoundaries => "sentence_boundaries",
            Self::Regex => "regex",
            Self::Lexicon => "lexicon",
            Self::Morphology => "morphology",
            Self::Syntax => "syntax",
            Self::Semantics => "semantics",
            Self::NamedEntities => "named_entities",
            Self::WordFormation => "word_formation",
            Self::Stress => "stress",
            Self::Benchmark => "benchmark",
        })
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Detector {
    Regex {
        pattern: String,
        message: String,
        #[serde(default)]
        replacement: Option<String>,
    },
    RepeatedWord {
        message: String,
    },
    MultipleSpaces {
        message: String,
        replacement: String,
    },
    NoWhitespaceBeforePunctuation {
        punctuation: String,
        message: String,
    },
    MissingWhitespaceAfterPunctuation {
        message: String,
    },
    MissingSentenceTerminal {
        message: String,
        replacement: String,
    },
    SentenceInitialLowercase {
        message: String,
    },
    ParticleHyphenMissing {
        bases: Vec<String>,
        particles: Vec<String>,
        message: String,
    },
    CliticHyphenMissing {
        group: String,
        message: String,
    },
    SeparateParticleHyphenated {
        particles: Vec<String>,
        message: String,
    },
    MissingCommaBeforeSubordinator {
        markers: Vec<String>,
        message: String,
    },
    MissingCommaBeforeRelativeClauseBasic {
        message: String,
    },
    MissingCommaAfterRelativeClauseBasic {
        message: String,
    },
    MissingCommaBeforeRelativeClauseExpanded {
        message: String,
    },
    MissingCommaAfterRelativeClauseExpanded {
        message: String,
    },
    MissingCommaBeforePostpositiveParticipleBasic {
        message: String,
    },
    MissingCommaAfterPostpositiveParticipleBasic {
        message: String,
    },
    MissingCommaBeforePostpositiveParticipleExpanded {
        message: String,
    },
    MissingCommaAfterPostpositiveParticipleExpanded {
        message: String,
    },
    IntroductoryPhraseComma {
        phrases: Vec<String>,
        message: String,
    },
    IntroductoryParentheticalPunctuation {
        phrases: Vec<String>,
        #[serde(default)]
        initial_phrases: Vec<String>,
        message: String,
    },
    CoordinationCommaBasic {
        message: String,
    },
    RepeatedCoordinationComma {
        conjunctions: Vec<String>,
        message: String,
    },
    PhraseologicalCoordinationComma {
        message: String,
    },
    AdversativeConjunctionCommaBasic {
        conjunctions: Vec<String>,
        message: String,
    },
    CompoundSentenceCommaBasic {
        conjunctions: Vec<String>,
        message: String,
    },
    CommonElementCompoundComma {
        conjunctions: Vec<String>,
        message: String,
    },
    HomogeneousSubordinateCoordinationComma {
        message: String,
    },
    ConjunctionJunctionCommaGraph {
        message: String,
    },
    InitialGerundCommaBasic {
        message: String,
    },
    GerundClauseCommaExpanded {
        message: String,
    },
    InitialSubordinateInstructionCommaBasic {
        markers: Vec<String>,
        message: String,
    },
    DirectSpeechColonBasic {
        speech_verbs: Vec<String>,
        message: String,
    },
    InanimateProperNominalDashBasic {
        message: String,
    },
    ResultativeConnectorCommaBasic {
        connectors: Vec<String>,
        message: String,
    },
    ExplanatoryConnectorCommaBasic {
        phrases: Vec<String>,
        message: String,
    },
    KakTakICommaBasic {
        message: String,
    },
    UnbalancedQuotes {
        message: String,
    },
    UnpairedDelimiters {
        #[serde(default)]
        pairs: Vec<String>,
        message: String,
    },
    MixedAlphabetWord {
        message: String,
    },
    TechnicalCompoundHyphenMissing {
        prefixes: Vec<String>,
        heads: Vec<String>,
        message: String,
    },
    ConfusableTokens {
        forms: Vec<String>,
        message: String,
    },
    PhraseMap {
        forms: Vec<String>,
        message: String,
    },
    CaseSensitivePhraseMap {
        forms: Vec<String>,
        #[serde(default)]
        focus_changed_word: bool,
        message: String,
    },
    CyrillicLexiconTypoBasic {
        message: String,
    },
    CyrillicSingleSubstitution {
        message: String,
    },
    SibilantOYoAdjectiveFamily {
        families: Vec<String>,
        endings: Vec<String>,
        message: String,
    },
    ZhiShiChaShcha {
        #[serde(default)]
        exceptions: Vec<String>,
        message: String,
    },
    TsyaHeuristic {
        infinitive_triggers: Vec<String>,
        finite_subjects: Vec<String>,
        message: String,
    },
    TakiParticleHyphenBasic {
        message: String,
    },
    ImperativeKaHyphenBasic {
        message: String,
    },
    PostpositiveDeHyphenBasic {
        message: String,
    },
    NegatedVerbSpacingBasic {
        message: String,
    },
    NegatedParticipleDependentWordBasic {
        message: String,
    },
    NegatedParticiplePreposedDependencyExpanded {
        message: String,
    },
    NegatedShortParticipleBasic {
        message: String,
    },
    NegatedShortParticipleExpanded {
        message: String,
    },
    ShortParticipleSingleNBasic {
        message: String,
    },
    FullParticipleDoubleNBasic {
        #[serde(default)]
        safe_replacements: Vec<String>,
        message: String,
    },
    NeOppositionBasic {
        oppositions: Vec<String>,
        message: String,
    },
    NeParticipleOppositionExpanded {
        oppositions: Vec<String>,
        message: String,
    },
    AdjNounAgreementDemo {
        message: String,
    },
    NominalGroupModifierAgreementBasic {
        message: String,
    },
    NominalModifierAgreementExpanded {
        message: String,
    },
    PostpositiveParticipleAgreementBasic {
        message: String,
    },
    ParticipleAgreementExpanded {
        message: String,
    },
    RelativePronounAntecedentAgreementBasic {
        message: String,
    },
    RelativePronounAntecedentAgreementExpanded {
        message: String,
    },
    RelativePronounCaseRoleBasic {
        message: String,
    },
    RelativePronounCaseRoleExpanded {
        message: String,
    },
    SubjectPredicateAgreementBasic {
        message: String,
    },
    SubjectPredicateAgreementExpanded {
        message: String,
    },
    CoordinatedSubjectPredicateAgreementPrecise {
        message: String,
    },
    SubjectPredicateOrderExpanded {
        message: String,
    },
    PrepositionGovernmentBasic {
        message: String,
    },
    PrepositionGovernmentExpanded {
        forms: Vec<String>,
        message: String,
    },
    AfterEventPoCaseBasic {
        forms: Vec<String>,
        #[serde(default)]
        temporal_markers: Vec<String>,
        message: String,
    },
    PrepositionNominalGroupGovernmentBasic {
        message: String,
    },
    VerbGovernmentBasic {
        message: String,
    },
    ShortAdjectiveGovernmentBasic {
        message: String,
    },
    AdjectiveGovernmentExpandedBasic {
        message: String,
    },
    NounGovernmentExpanded {
        message: String,
    },
    NumeralNounAgreementBasic {
        message: String,
    },
    NumeralGovernmentExpanded {
        message: String,
    },
    ObaObeGenderAgreementBasic {
        message: String,
    },
    PoltoraAgreementBasic {
        message: String,
    },
    CollectiveFeminineNounBasic {
        message: String,
    },
    NumeralNominalGroupAgreementBasic {
        message: String,
    },
    CompoundNumeralNominalGroupAgreementBasic {
        message: String,
    },
    TypedCompoundNumeralNominalGroupAgreementBasic {
        message: String,
    },
    CompoundNumeralNominalAgreementExpanded {
        message: String,
    },
    SpaceAfterOpeningPunctuation {
        message: String,
    },
    SpaceBeforeClosingQuote {
        message: String,
    },
    HyphenInsteadOfDash {
        message: String,
    },
    DashSpacing {
        message: String,
    },
    MultiplePunctuation {
        message: String,
    },
    NumberUnitSpacing {
        units: Vec<String>,
        message: String,
    },
    PolCompoundHyphenMissing {
        message: String,
    },
    PrefixFinalZSAssimilation {
        message: String,
    },
    PrefixInitialIYShift {
        message: String,
    },
    DocumentAbbreviationExpansion {
        message: String,
    },
    DocumentStyleConsistency {
        message: String,
    },
    Manual {
        note: String,
    },
}
