// Contextual morphological disambiguation: typed trace model.
//
// The constraint engine removes readings that are impossible in their local
// context. Every removal is recorded here so the debug layer can prove why a
// reading disappeared, and so a regression can pin the exact elimination.
// Invariant: a token never loses its last reading.

/// Which constraint eliminated a reading.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisambiguationConstraint {
    /// A lowercase common-noun reading outranks homonymous proper-name readings.
    LowercaseCommonNounPreference,
    /// A reliable preposition restricts the case of the next nominal token.
    PrepositionCaseGovernment,
    /// A finite verb or gerund reading cannot directly follow a preposition.
    PrepositionVerbExclusion,
    /// A reading is kept only if its case is licensed by an adjacent verb's
    /// modeled direct-object valency.
    VerbCaseGovernment,
    /// A nominal reading is kept only if its case is licensed by a matched
    /// short-adjective valency frame.
    AdjectiveCaseGovernment,
    /// A noun reading is kept only if its case/number can satisfy a reliable
    /// nominative/accusative numeral government relation.
    NumeralCaseNumberGovernment,
    CompoundNumeralCaseAgreement,
    /// A reading is kept only if it agrees with at least one reading of a
    /// reliable adjacent modifier/head partner.
    ModifierHeadAgreement,
    /// A non-predicate reading is removed when local structure proves that the
    /// token occupies a predicate slot independently of agreement compatibility.
    SubjectPredicateRoleProjection,
    /// A reading is kept only if it participates in a compatible adjacent
    /// subject-predicate pair licensed by the local context.
    SubjectPredicateAgreement,
    /// An ambiguous `который` form is projected to nominative when an
    /// immediately following reliable intransitive predicate proves a subject slot.
    RelativePronounSubjectProjection,
    /// An ambiguous `который` form is projected to accusative when a local
    /// transitive predicate has a separately proven nominative subject.
    RelativePronounObjectProjection,
}

impl DisambiguationConstraint {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LowercaseCommonNounPreference => "lowercase_common_noun_preference",
            Self::PrepositionCaseGovernment => "preposition_case_government",
            Self::PrepositionVerbExclusion => "preposition_verb_exclusion",
            Self::VerbCaseGovernment => "verb_case_government",
            Self::AdjectiveCaseGovernment => "adjective_case_government",
            Self::NumeralCaseNumberGovernment => "numeral_case_number_government",
            Self::CompoundNumeralCaseAgreement => "compound_numeral_case_agreement",
            Self::ModifierHeadAgreement => "modifier_head_agreement",
            Self::SubjectPredicateRoleProjection => "subject_predicate_role_projection",
            Self::SubjectPredicateAgreement => "subject_predicate_agreement",
            Self::RelativePronounSubjectProjection => "relative_pronoun_subject_projection",
            Self::RelativePronounObjectProjection => "relative_pronoun_object_projection",
        }
    }
}

/// Machine-readable proof for one eliminated reading.
#[derive(Debug, Clone, Eq, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct ReadingElimination {
    pub token_index: crate::analysis::TokenIndex,
    pub form: String,
    pub eliminated_lemma: String,
    pub eliminated_pos: crate::morph::PartOfSpeech,
    /// Compact `key=value|...` rendering of the eliminated reading's features.
    pub eliminated_features: String,
    pub constraint: DisambiguationConstraint,
    /// Token that licensed the elimination (e.g. the governing preposition).
    pub evidence_token_index: crate::analysis::TokenIndex,
    pub evidence_form: String,
    pub explanation: String,
}

/// Full trace of a disambiguation run over one document.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct DisambiguationTrace {
    pub eliminations: Vec<ReadingElimination>,
    /// Fixpoint passes executed (constraints can enable each other).
    pub passes: usize,
}

impl DisambiguationTrace {
    pub fn is_empty(&self) -> bool {
        self.eliminations.is_empty()
    }

    pub fn eliminations_for_token(
        &self,
        token_index: crate::analysis::TokenIndex,
    ) -> Vec<&ReadingElimination> {
        self.eliminations
            .iter()
            .filter(|item| item.token_index == token_index)
            .collect()
    }
}
