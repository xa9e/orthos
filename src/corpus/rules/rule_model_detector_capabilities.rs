impl Rule {
    fn capabilities_implied_by_detector(&self) -> Vec<Capability> {
        match &self.detector {
            Detector::AdjNounAgreementDemo { .. } => vec![Capability::Morphology],
            Detector::NominalGroupModifierAgreementBasic { .. }
            | Detector::NominalModifierAgreementExpanded { .. }
            | Detector::PostpositiveParticipleAgreementBasic { .. }
            | Detector::ParticipleAgreementExpanded { .. }
            | Detector::RelativePronounAntecedentAgreementBasic { .. }
            | Detector::RelativePronounAntecedentAgreementExpanded { .. }
            | Detector::RelativePronounCaseRoleBasic { .. }
            | Detector::RelativePronounCaseRoleExpanded { .. }
            | Detector::SubjectPredicateAgreementBasic { .. }
            | Detector::SubjectPredicateAgreementExpanded { .. }
            | Detector::CoordinatedSubjectPredicateAgreementPrecise { .. }
            | Detector::SubjectPredicateOrderExpanded { .. } => {
                vec![Capability::Tokenization, Capability::Morphology, Capability::Syntax]
            }
            Detector::TsyaHeuristic { .. }
            | Detector::TakiParticleHyphenBasic { .. }
            | Detector::ImperativeKaHyphenBasic { .. }
            | Detector::PostpositiveDeHyphenBasic { .. }
            | Detector::NegatedVerbSpacingBasic { .. }
            | Detector::NegatedShortParticipleBasic { .. }
            | Detector::NegatedShortParticipleExpanded { .. }
            | Detector::ShortParticipleSingleNBasic { .. } => {
                vec![Capability::Tokenization, Capability::Morphology]
            }
            Detector::NegatedParticipleDependentWordBasic { .. }
            | Detector::FullParticipleDoubleNBasic { .. }
            | Detector::NegatedParticiplePreposedDependencyExpanded { .. } => {
                vec![Capability::Tokenization, Capability::Morphology, Capability::Syntax]
            }
            Detector::NeOppositionBasic { .. }
            | Detector::NeParticipleOppositionExpanded { .. } => {
                vec![Capability::Tokenization, Capability::Morphology, Capability::Syntax]
            }
            Detector::PhraseMap { .. } | Detector::ConfusableTokens { .. } => {
                vec![Capability::Tokenization, Capability::Lexicon]
            }
            Detector::CaseSensitivePhraseMap { .. } => vec![Capability::Tokenization],
            Detector::CyrillicLexiconTypoBasic { .. }
            | Detector::CyrillicSingleSubstitution { .. } => {
                vec![Capability::Tokenization, Capability::Morphology]
            }
            Detector::ParticleHyphenMissing { .. } => vec![Capability::Tokenization, Capability::Lexicon],
            Detector::CliticHyphenMissing { .. } => {
                vec![Capability::Tokenization, Capability::WordFormation]
            }
            Detector::PolCompoundHyphenMissing { .. }
            | Detector::TechnicalCompoundHyphenMissing { .. } => {
                vec![Capability::Tokenization, Capability::WordFormation]
            }
            Detector::PrefixFinalZSAssimilation { .. } | Detector::PrefixInitialIYShift { .. } => {
                vec![Capability::Tokenization, Capability::Lexicon, Capability::WordFormation]
            }
            Detector::SibilantOYoAdjectiveFamily { .. } => vec![
                Capability::Tokenization,
                Capability::Lexicon,
                Capability::Morphology,
                Capability::WordFormation,
            ],
            Detector::RepeatedCoordinationComma { .. } => {
                vec![
                    Capability::Tokenization,
                    Capability::Morphology,
                    Capability::Syntax,
                ]
            }
            Detector::AdversativeConjunctionCommaBasic { .. } => {
                vec![
                    Capability::Tokenization,
                    Capability::SentenceBoundaries,
                    Capability::Morphology,
                ]
            }
            Detector::CompoundSentenceCommaBasic { .. }
            | Detector::CommonElementCompoundComma { .. }
            | Detector::HomogeneousSubordinateCoordinationComma { .. }
            | Detector::ConjunctionJunctionCommaGraph { .. } => {
                vec![
                    Capability::Tokenization,
                    Capability::SentenceBoundaries,
                    Capability::Morphology,
                    Capability::Syntax,
                ]
            }
            Detector::MissingCommaBeforeRelativeClauseBasic { .. }
            | Detector::MissingCommaAfterRelativeClauseBasic { .. }
            | Detector::MissingCommaBeforeRelativeClauseExpanded { .. }
            | Detector::MissingCommaAfterRelativeClauseExpanded { .. }
            | Detector::MissingCommaBeforePostpositiveParticipleBasic { .. }
            | Detector::MissingCommaAfterPostpositiveParticipleBasic { .. }
            | Detector::MissingCommaBeforePostpositiveParticipleExpanded { .. }
            | Detector::MissingCommaAfterPostpositiveParticipleExpanded { .. } => {
                vec![
                    Capability::Tokenization,
                    Capability::SentenceBoundaries,
                    Capability::Morphology,
                    Capability::Syntax,
                ]
            }
            Detector::InitialGerundCommaBasic { .. }
            | Detector::GerundClauseCommaExpanded { .. }
            | Detector::InitialSubordinateInstructionCommaBasic { .. }
            | Detector::DirectSpeechColonBasic { .. }
            | Detector::InanimateProperNominalDashBasic { .. }
            | Detector::ResultativeConnectorCommaBasic { .. }
            | Detector::ExplanatoryConnectorCommaBasic { .. }
            | Detector::IntroductoryPhraseComma { .. }
            | Detector::IntroductoryParentheticalPunctuation { .. } => {
                vec![Capability::Tokenization, Capability::SentenceBoundaries, Capability::Morphology, Capability::Syntax]
            }
            Detector::KakTakICommaBasic { .. } => {
                vec![Capability::Tokenization, Capability::SentenceBoundaries, Capability::Syntax]
            }
            Detector::RepeatedWord { .. } => vec![Capability::Tokenization, Capability::Morphology],
            Detector::NoWhitespaceBeforePunctuation { .. }
            | Detector::MissingWhitespaceAfterPunctuation { .. }
            | Detector::UnbalancedQuotes { .. }
            | Detector::UnpairedDelimiters { .. }
            | Detector::SpaceAfterOpeningPunctuation { .. }
            | Detector::SpaceBeforeClosingQuote { .. }
            | Detector::HyphenInsteadOfDash { .. }
            | Detector::DashSpacing { .. }
            | Detector::MultiplePunctuation { .. }
            | Detector::NumberUnitSpacing { .. }
            | Detector::CoordinationCommaBasic { .. }
            | Detector::PhraseologicalCoordinationComma { .. }
            | Detector::MissingCommaBeforeSubordinator { .. }
            | Detector::MixedAlphabetWord { .. }
            | Detector::ZhiShiChaShcha { .. } => vec![Capability::Tokenization],
            Detector::MultipleSpaces { .. }
            | Detector::Regex { .. }
            | Detector::SeparateParticleHyphenated { .. } => vec![Capability::Regex],
           Detector::SentenceInitialLowercase { .. } | Detector::MissingSentenceTerminal { .. } => {
               vec![Capability::SentenceBoundaries]
           }
            Detector::PrepositionGovernmentBasic { .. }
            | Detector::PrepositionGovernmentExpanded { .. }
            | Detector::AfterEventPoCaseBasic { .. }
            | Detector::PrepositionNominalGroupGovernmentBasic { .. }
            | Detector::NumeralNounAgreementBasic { .. }
            | Detector::NumeralGovernmentExpanded { .. }
            | Detector::ObaObeGenderAgreementBasic { .. }
            | Detector::PoltoraAgreementBasic { .. }
            | Detector::CollectiveFeminineNounBasic { .. }
            | Detector::NumeralNominalGroupAgreementBasic { .. }
            | Detector::CompoundNumeralNominalGroupAgreementBasic { .. }
            | Detector::TypedCompoundNumeralNominalGroupAgreementBasic { .. }
            | Detector::CompoundNumeralNominalAgreementExpanded { .. }
            | Detector::VerbGovernmentBasic { .. }
            | Detector::ShortAdjectiveGovernmentBasic { .. }
            | Detector::AdjectiveGovernmentExpandedBasic { .. }
            | Detector::NounGovernmentExpanded { .. } => {
                vec![Capability::Tokenization, Capability::Morphology, Capability::Syntax]
            }
            Detector::DocumentAbbreviationExpansion { .. }
            | Detector::DocumentStyleConsistency { .. } => {
                vec![Capability::Tokenization, Capability::Syntax]
            }
            Detector::Manual { .. } => Vec::new(),
        }
    }
}
