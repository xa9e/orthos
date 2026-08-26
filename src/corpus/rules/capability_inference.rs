const CAPABILITY_TEXT_MARKERS: &[(Capability, &[&str])] = &[
    (
        Capability::Morphology,
        &[
            "морфолог",
            "падеж",
            "род ",
            "числител",
            "склон",
            "спряж",
            "часть речи",
            "лемм",
            "словоформ",
            "инфинитив",
            "причаст",
            "деепричаст",
        ],
    ),
    (
        Capability::Syntax,
        &[
            "синтак",
            "dependency",
            "зависим",
            "подлежащ",
            "сказуем",
            "придаточ",
            "однород",
            "оборот",
            "clause",
            "parser",
            "координац",
            "управлен",
            "союз",
        ],
    ),
    (
        Capability::WordFormation,
        &[
            "словообраз",
            "морфем",
            "приставк",
            "суффикс",
            "корн",
            "производящ",
            "производн",
            "основ",
        ],
    ),
    (Capability::Stress, &["ударен", "ударён", "ударение"]),
];

fn contains_any_marker(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| haystack.contains(needle))
}

fn capability_label(capability: Capability) -> &'static str {
    match capability {
        Capability::Tokenization => "tokenization",
        Capability::SentenceBoundaries => "sentence_boundaries",
        Capability::Regex => "regex",
        Capability::Lexicon => "lexicon",
        Capability::Morphology => "morphology",
        Capability::Syntax => "syntax",
        Capability::Semantics => "semantics",
        Capability::NamedEntities => "named_entities",
        Capability::WordFormation => "word_formation",
        Capability::Stress => "stress",
        Capability::Benchmark => "benchmark",
    }
}

fn validate_rule_ref_list(owner_id: &RuleId, field: &str, values: &[RuleId]) -> Result<()> {
    let mut seen = HashSet::new();
    for value in values {
        if !seen.insert(value) {
            anyhow::bail!("rule `{owner_id}` contains duplicate {field} `{value}`");
        }
    }
    Ok(())
}

fn validate_optional_non_empty(field: &str, value: Option<&str>) -> Result<()> {
    if matches!(value, Some(value) if value.trim().is_empty()) {
        anyhow::bail!("{field} must not be empty");
    }
    Ok(())
}

fn validate_string_list(field: &str, values: &[String]) -> Result<()> {
    let mut seen = HashSet::new();
    for value in values {
        if value.trim().is_empty() {
            anyhow::bail!("{field} contains an empty value");
        }
        if !seen.insert(value.as_str()) {
            anyhow::bail!("{field} contains duplicate value `{value}`");
        }
    }
    Ok(())
}

fn validate_conditions(field: &str, values: &[RuleCondition]) -> Result<()> {
    for (index, value) in values.iter().enumerate() {
        value.validate(field, index)?;
    }
    Ok(())
}

fn extend_unique(out: &mut Vec<Capability>, capabilities: &[Capability]) {
    for capability in capabilities {
        if !out.contains(capability) {
            out.push(*capability);
        }
    }
}

fn capabilities_for_rule_family(rule_family: RuleFamily) -> &'static [Capability] {
    match rule_family {
        RuleFamily::Orthography | RuleFamily::Punctuation | RuleFamily::Typography => {
            &[Capability::Tokenization]
        }
        RuleFamily::Grammar | RuleFamily::MorphologyDependent => &[Capability::Morphology],
        RuleFamily::SyntaxDependent => &[Capability::Syntax],
        RuleFamily::WordFormation => &[Capability::WordFormation],
        RuleFamily::StressDependent => &[Capability::Stress],
        RuleFamily::LexicalStyle => &[Capability::Lexicon],
    }
}

fn capabilities_for_pattern_kind(kind: PatternKind) -> &'static [Capability] {
    match kind {
        PatternKind::Surface | PatternKind::TokenSequence | PatternKind::PunctuationContext => {
            &[Capability::Tokenization]
        }
        PatternKind::Regex => &[Capability::Regex],
        PatternKind::Morphological => &[Capability::Morphology],
        PatternKind::Syntactic | PatternKind::Dependency => &[Capability::Syntax],
        PatternKind::WordFormation => &[Capability::WordFormation],
        PatternKind::Stress => &[Capability::Stress],
        PatternKind::LexicalSet => &[Capability::Lexicon],
    }
}

fn capabilities_for_linguistic_concept(kind: LinguisticConcept) -> &'static [Capability] {
    match kind {
        LinguisticConcept::Agreement | LinguisticConcept::Morphology => &[Capability::Morphology],
        LinguisticConcept::Government => &[Capability::Syntax, Capability::Morphology],
        LinguisticConcept::Coordination
        | LinguisticConcept::ClauseBoundary
        | LinguisticConcept::ParentheticalExpression
        | LinguisticConcept::DirectSpeech
        | LinguisticConcept::Syntax => &[Capability::Syntax],
        LinguisticConcept::Derivation => &[Capability::WordFormation],
        LinguisticConcept::SpellingPattern
        | LinguisticConcept::TokenContext
        | LinguisticConcept::SentenceBoundary => &[Capability::Tokenization],
        LinguisticConcept::StressRequirement => &[Capability::Stress],
        LinguisticConcept::IdiomFixedExpressionException
        | LinguisticConcept::Lexical
        | LinguisticConcept::StyleRegister
        | LinguisticConcept::NamedEntity => &[Capability::Lexicon],
    }
}

impl Rule {
    fn capability_text(&self) -> String {
        let mut parts = vec![self.id.as_str(), self.title.as_str()];
        if let Some(value) = self.rationale.as_deref() {
            parts.push(value);
        }
        if let Some(value) = self.explanation.as_deref() {
            parts.push(value);
        }
        if let Some(value) = self.suggestion.as_deref() {
            parts.push(value);
        }
        match &self.detector {
            Detector::Manual { note } => parts.push(note),
            Detector::Regex { message, .. }
            | Detector::RepeatedWord { message }
            | Detector::MultipleSpaces { message, .. }
            | Detector::NoWhitespaceBeforePunctuation { message, .. }
            | Detector::MissingWhitespaceAfterPunctuation { message }
            | Detector::MissingSentenceTerminal { message, .. }
            | Detector::SentenceInitialLowercase { message }
            | Detector::ParticleHyphenMissing { message, .. }
            | Detector::CliticHyphenMissing { message, .. }
            | Detector::SeparateParticleHyphenated { message, .. }
            | Detector::MissingCommaBeforeSubordinator { message, .. }
            | Detector::MissingCommaBeforeRelativeClauseBasic { message }
            | Detector::MissingCommaAfterRelativeClauseBasic { message }
            | Detector::MissingCommaBeforeRelativeClauseExpanded { message }
            | Detector::MissingCommaAfterRelativeClauseExpanded { message }
            | Detector::MissingCommaBeforePostpositiveParticipleBasic { message }
            | Detector::MissingCommaAfterPostpositiveParticipleBasic { message }
            | Detector::MissingCommaBeforePostpositiveParticipleExpanded { message }
            | Detector::MissingCommaAfterPostpositiveParticipleExpanded { message }
            | Detector::IntroductoryPhraseComma { message, .. }
            | Detector::IntroductoryParentheticalPunctuation { message, .. }
            | Detector::CoordinationCommaBasic { message }
            | Detector::RepeatedCoordinationComma { message, .. }
            | Detector::PhraseologicalCoordinationComma { message }
            | Detector::AdversativeConjunctionCommaBasic { message, .. }
            | Detector::CompoundSentenceCommaBasic { message, .. }
            | Detector::CommonElementCompoundComma { message, .. }
            | Detector::HomogeneousSubordinateCoordinationComma { message }
            | Detector::ConjunctionJunctionCommaGraph { message }
            | Detector::InitialGerundCommaBasic { message }
            | Detector::GerundClauseCommaExpanded { message }
            | Detector::InitialSubordinateInstructionCommaBasic { message, .. }
            | Detector::DirectSpeechColonBasic { message, .. }
            | Detector::InanimateProperNominalDashBasic { message }
            | Detector::ResultativeConnectorCommaBasic { message, .. }
            | Detector::ExplanatoryConnectorCommaBasic { message, .. }
            | Detector::KakTakICommaBasic { message }
            | Detector::UnbalancedQuotes { message }
            | Detector::UnpairedDelimiters { message, .. }
            | Detector::MixedAlphabetWord { message }
            | Detector::TechnicalCompoundHyphenMissing { message, .. }
            | Detector::ConfusableTokens { message, .. }
            | Detector::PhraseMap { message, .. }
            | Detector::CaseSensitivePhraseMap { message, .. }
            | Detector::CyrillicLexiconTypoBasic { message }
            | Detector::CyrillicSingleSubstitution { message }
            | Detector::ZhiShiChaShcha { message, .. }
            | Detector::TsyaHeuristic { message, .. }
            | Detector::TakiParticleHyphenBasic { message }
            | Detector::ImperativeKaHyphenBasic { message }
            | Detector::PostpositiveDeHyphenBasic { message }
            | Detector::NegatedVerbSpacingBasic { message }
            | Detector::NegatedParticipleDependentWordBasic { message }
            | Detector::NegatedParticiplePreposedDependencyExpanded { message }
            | Detector::NegatedShortParticipleBasic { message }
            | Detector::NegatedShortParticipleExpanded { message }
            | Detector::ShortParticipleSingleNBasic { message }
            | Detector::FullParticipleDoubleNBasic { message, .. }
            | Detector::NeOppositionBasic { message, .. }
            | Detector::NeParticipleOppositionExpanded { message, .. }
            | Detector::AdjNounAgreementDemo { message }
            | Detector::NominalGroupModifierAgreementBasic { message }
            | Detector::NominalModifierAgreementExpanded { message }
            | Detector::PostpositiveParticipleAgreementBasic { message }
            | Detector::ParticipleAgreementExpanded { message }
            | Detector::RelativePronounAntecedentAgreementBasic { message }
            | Detector::RelativePronounAntecedentAgreementExpanded { message }
            | Detector::RelativePronounCaseRoleBasic { message }
            | Detector::RelativePronounCaseRoleExpanded { message }
            | Detector::SubjectPredicateAgreementBasic { message }
            | Detector::SubjectPredicateAgreementExpanded { message }
            | Detector::CoordinatedSubjectPredicateAgreementPrecise { message }
            | Detector::SubjectPredicateOrderExpanded { message }
            | Detector::PrepositionGovernmentBasic { message }
            | Detector::PrepositionGovernmentExpanded { message, .. }
            | Detector::AfterEventPoCaseBasic { message, .. }
            | Detector::PrepositionNominalGroupGovernmentBasic { message }
            | Detector::NumeralNounAgreementBasic { message }
            | Detector::NumeralGovernmentExpanded { message }
            | Detector::ObaObeGenderAgreementBasic { message }
            | Detector::PoltoraAgreementBasic { message }
            | Detector::CollectiveFeminineNounBasic { message }
            | Detector::NumeralNominalGroupAgreementBasic { message }
            | Detector::CompoundNumeralNominalGroupAgreementBasic { message }
            | Detector::TypedCompoundNumeralNominalGroupAgreementBasic { message }
            | Detector::CompoundNumeralNominalAgreementExpanded { message }
            | Detector::SpaceAfterOpeningPunctuation { message }
            | Detector::SpaceBeforeClosingQuote { message }
            | Detector::HyphenInsteadOfDash { message }
            | Detector::DashSpacing { message }
            | Detector::MultiplePunctuation { message }
            | Detector::NumberUnitSpacing { message, .. }
            | Detector::PolCompoundHyphenMissing { message }
            | Detector::PrefixFinalZSAssimilation { message }
            | Detector::PrefixInitialIYShift { message }
            | Detector::SibilantOYoAdjectiveFamily { message, .. }
            | Detector::DocumentAbbreviationExpansion { message }
            | Detector::DocumentStyleConsistency { message }
            | Detector::VerbGovernmentBasic { message }
            | Detector::ShortAdjectiveGovernmentBasic { message }
            | Detector::AdjectiveGovernmentExpandedBasic { message } => parts.push(message),
            | Detector::NounGovernmentExpanded { message } => parts.push(message),
        }
        parts.extend(self.tags.iter().map(String::as_str));
        parts.join(" ").to_lowercase()
    }
}
