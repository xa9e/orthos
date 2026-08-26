impl Detector {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Regex { .. } => "regex",
            Self::RepeatedWord { .. } => "repeated_word",
            Self::MultipleSpaces { .. } => "multiple_spaces",
            Self::NoWhitespaceBeforePunctuation { .. } => "no_whitespace_before_punctuation",
            Self::MissingWhitespaceAfterPunctuation { .. } => {
                "missing_whitespace_after_punctuation"
            }
            Self::MissingSentenceTerminal { .. } => "missing_sentence_terminal",
            Self::SentenceInitialLowercase { .. } => "sentence_initial_lowercase",
            Self::ParticleHyphenMissing { .. } => "particle_hyphen_missing",
            Self::CliticHyphenMissing { .. } => "clitic_hyphen_missing",
            Self::SeparateParticleHyphenated { .. } => "separate_particle_hyphenated",
            Self::MissingCommaBeforeSubordinator { .. } => "missing_comma_before_subordinator",
            Self::MissingCommaBeforeRelativeClauseBasic { .. } => {
                "missing_comma_before_relative_clause_basic"
            }
            Self::MissingCommaAfterRelativeClauseBasic { .. } => {
                "missing_comma_after_relative_clause_basic"
            }
            Self::MissingCommaBeforeRelativeClauseExpanded { .. } => {
                "missing_comma_before_relative_clause_expanded"
            }
            Self::MissingCommaAfterRelativeClauseExpanded { .. } => {
                "missing_comma_after_relative_clause_expanded"
            }
            Self::MissingCommaBeforePostpositiveParticipleBasic { .. } => {
                "missing_comma_before_postpositive_participle_basic"
            }
            Self::MissingCommaAfterPostpositiveParticipleBasic { .. } => {
                "missing_comma_after_postpositive_participle_basic"
            }
            Self::MissingCommaBeforePostpositiveParticipleExpanded { .. } => {
                "missing_comma_before_postpositive_participle_expanded"
            }
            Self::MissingCommaAfterPostpositiveParticipleExpanded { .. } => {
                "missing_comma_after_postpositive_participle_expanded"
            }
            Self::IntroductoryPhraseComma { .. } => "introductory_phrase_comma",
            Self::IntroductoryParentheticalPunctuation { .. } => {
                "introductory_parenthetical_punctuation"
            }
            Self::CoordinationCommaBasic { .. } => "coordination_comma_basic",
            Self::RepeatedCoordinationComma { .. } => "repeated_coordination_comma",
            Self::PhraseologicalCoordinationComma { .. } => "phraseological_coordination_comma",
            Self::AdversativeConjunctionCommaBasic { .. } => "adversative_conjunction_comma_basic",
            Self::CompoundSentenceCommaBasic { .. } => "compound_sentence_comma_basic",
            Self::CommonElementCompoundComma { .. } => "common_element_compound_comma",
            Self::HomogeneousSubordinateCoordinationComma { .. } => {
                "homogeneous_subordinate_coordination_comma"
            }
            Self::ConjunctionJunctionCommaGraph { .. } => "conjunction_junction_comma_graph",
            Self::InitialGerundCommaBasic { .. } => "initial_gerund_comma_basic",
            Self::GerundClauseCommaExpanded { .. } => "gerund_clause_comma_expanded",
            Self::InitialSubordinateInstructionCommaBasic { .. } => "initial_subordinate_instruction_comma_basic",
            Self::DirectSpeechColonBasic { .. } => "direct_speech_colon_basic",
            Self::InanimateProperNominalDashBasic { .. } => {
                "inanimate_proper_nominal_dash_basic"
            Self::InitialSubordinateInstructionCommaBasic { .. } => {
                "initial_subordinate_instruction_comma_basic"
            }
            Self::DirectSpeechColonBasic { .. } => "direct_speech_colon_basic",
            Self::InanimateProperNominalDashBasic { .. } => "inanimate_proper_nominal_dash_basic",
            Self::ResultativeConnectorCommaBasic { .. } => "resultative_connector_comma_basic",
            Self::ExplanatoryConnectorCommaBasic { .. } => "explanatory_connector_comma_basic",
            Self::KakTakICommaBasic { .. } => "kak_tak_i_comma_basic",
            Self::UnbalancedQuotes { .. } => "unbalanced_quotes",
            Self::UnpairedDelimiters { .. } => "unpaired_delimiters",
            Self::MixedAlphabetWord { .. } => "mixed_alphabet_word",
            Self::TechnicalCompoundHyphenMissing { .. } => "technical_compound_hyphen_missing",
            Self::ConfusableTokens { .. } => "confusable_tokens",
            Self::PhraseMap { .. } => "phrase_map",
            Self::CaseSensitivePhraseMap { .. } => "case_sensitive_phrase_map",
            Self::CyrillicLexiconTypoBasic { .. } => "cyrillic_lexicon_typo_basic",
            Self::ZhiShiChaShcha { .. } => "zhi_shi_cha_shcha",
            Self::TsyaHeuristic { .. } => "tsya_heuristic",
            Self::TakiParticleHyphenBasic { .. } => "taki_particle_hyphen_basic",
            Self::ImperativeKaHyphenBasic { .. } => "imperative_ka_hyphen_basic",
            Self::PostpositiveDeHyphenBasic { .. } => "postpositive_de_hyphen_basic",
            Self::NegatedVerbSpacingBasic { .. } => "negated_verb_spacing_basic",
            Self::NegatedParticipleDependentWordBasic { .. } => {
                "negated_participle_dependent_word_basic"
            }
            Self::NegatedShortParticipleBasic { .. } => "negated_short_participle_basic",
            Self::ShortParticipleSingleNBasic { .. } => "short_participle_single_n_basic",
            Self::NeOppositionBasic { .. } => "ne_opposition_basic",
            Self::AdjNounAgreementDemo { .. } => "adj_noun_agreement_demo",
            Self::NominalGroupModifierAgreementBasic { .. } => "nominal_group_modifier_agreement_basic",
            Self::NominalModifierAgreementExpanded { .. } => "nominal_modifier_agreement_expanded",
            Self::NominalGroupModifierAgreementBasic { .. } => {
                "nominal_group_modifier_agreement_basic"
            }
            Self::PostpositiveParticipleAgreementBasic { .. } => {
                "postpositive_participle_agreement_basic"
            }
            Self::ParticipleAgreementExpanded { .. } => "participle_agreement_expanded",
            Self::RelativePronounAntecedentAgreementBasic { .. } => {
                "relative_pronoun_antecedent_agreement_basic"
            }
            Self::RelativePronounAntecedentAgreementExpanded { .. } => {
                "relative_pronoun_antecedent_agreement_expanded"
            }
            Self::RelativePronounCaseRoleBasic { .. } => {
                "relative_pronoun_case_role_basic"
            }
            Self::RelativePronounCaseRoleExpanded { .. } => {
                "relative_pronoun_case_role_expanded"
            }
            Self::RelativePronounCaseRoleBasic { .. } => "relative_pronoun_case_role_basic",
            Self::SubjectPredicateAgreementBasic { .. } => "subject_predicate_agreement_basic",
            Self::SubjectPredicateAgreementExpanded { .. } => "subject_predicate_agreement_expanded",
            Self::CoordinatedSubjectPredicateAgreementPrecise { .. } => {
                "coordinated_subject_predicate_agreement_precise"
            }
            Self::SubjectPredicateOrderExpanded { .. } => "subject_predicate_order_expanded",
            Self::PrepositionGovernmentBasic { .. } => "preposition_government_basic",
            Self::PrepositionGovernmentExpanded { .. } => "preposition_government_expanded",
            Self::AfterEventPoCaseBasic { .. } => "after_event_po_case_basic",
            Self::PrepositionNominalGroupGovernmentBasic { .. } => "preposition_nominal_group_government_basic",
            Self::PrepositionNominalGroupGovernmentBasic { .. } => {
                "preposition_nominal_group_government_basic"
            }
            Self::VerbGovernmentBasic { .. } => "verb_government_basic",
            Self::ShortAdjectiveGovernmentBasic { .. } => "short_adjective_government_basic",
            Self::AdjectiveGovernmentExpandedBasic { .. } => "adjective_government_expanded_basic",
            Self::NounGovernmentExpanded { .. } => "noun_government_expanded",
            Self::NumeralNounAgreementBasic { .. } => "numeral_noun_agreement_basic",
            Self::NumeralGovernmentExpanded { .. } => "numeral_government_expanded",
            Self::ObaObeGenderAgreementBasic { .. } => "oba_obe_gender_agreement_basic",
            Self::PoltoraAgreementBasic { .. } => "poltora_agreement_basic",
            Self::CollectiveFeminineNounBasic { .. } => "collective_feminine_noun_basic",
            Self::NumeralNominalGroupAgreementBasic { .. } => {
                "numeral_nominal_group_agreement_basic"
            }
            Self::CompoundNumeralNominalGroupAgreementBasic { .. } => {
                "compound_numeral_nominal_group_agreement_basic"
            }
            Self::TypedCompoundNumeralNominalGroupAgreementBasic { .. } => {
                "typed_compound_numeral_nominal_group_agreement_basic"
            }
            Self::CompoundNumeralNominalAgreementExpanded { .. } => {
                "compound_numeral_nominal_agreement_expanded"
            }
            Self::SpaceAfterOpeningPunctuation { .. } => "space_after_opening_punctuation",
            Self::SpaceBeforeClosingQuote { .. } => "space_before_closing_quote",
            Self::HyphenInsteadOfDash { .. } => "hyphen_instead_of_dash",
            Self::DashSpacing { .. } => "dash_spacing",
            Self::MultiplePunctuation { .. } => "multiple_punctuation",
            Self::NumberUnitSpacing { .. } => "number_unit_spacing",
            Self::PolCompoundHyphenMissing { .. } => "pol_compound_hyphen_missing",
            Self::PrefixFinalZSAssimilation { .. } => "prefix_final_z_s_assimilation",
            Self::PrefixInitialIYShift { .. } => "prefix_initial_i_y_shift",
            Self::DocumentAbbreviationExpansion { .. } => "document_abbreviation_expansion",
            Self::DocumentStyleConsistency { .. } => "document_style_consistency",
            Self::Manual { .. } => "manual",
        }
    }
}
