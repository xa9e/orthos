#[derive(Debug, Clone, Default)]
pub struct CheckOptions {
    pub rule_filter: RuleFilter,
    pub suppressions: SuppressionOptions,
    pub collect_timings: bool,
    pub execution_strategy: ExecutionStrategy,
    pub debug: DebugOptions,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Deserialize, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionStrategy {
    #[default]
    Serial,
    DeterministicParallel,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum Profile {
    #[default]
    Default,
    /// Low-noise spelling and agreement checks for unfinished messages.
    Chat,
    Strict,
    TypographyOnly,
    GrammarResearch,
}

impl Profile {
    pub fn matches(self, rule: &Rule) -> bool {
        match self {
            Self::Default => rule.is_default_safe(),
            Self::Chat => matches_chat_rule(rule),
            Self::Strict => rule.status == RuleStatus::Implemented,
            Self::TypographyOnly => {
                rule.status == RuleStatus::Implemented && rule.domain == Domain::Typography
            }
            Self::GrammarResearch => {
                rule.status == RuleStatus::Research && rule.domain == Domain::Grammar
            }
        }
    }
}

/// Select the live plan before analysis, not after rendering diagnostics. The
/// checker, fix verification, editor previews and rule listings must agree.
/// Only reviewed detector families are eligible: new rules should not silently
/// turn a message into a document with casing, typography or style demands.
fn matches_chat_rule(rule: &Rule) -> bool {
    use crate::corpus::Detector;

    // The document detector is advanced. Its Chat runner is a distinct,
    // full-dictionary-only review path; never admit the whole rule family.
    if rule.id == "ru.grammar.relative_pronoun_case_role_basic" {
        return rule.status == RuleStatus::Implemented
            && rule.domain == Domain::Grammar
            && matches!(rule.detector, Detector::RelativePronounCaseRoleBasic { .. })
            && !rule.tags.iter().any(|tag| tag == "casing");
    }
    if !rule.is_default_safe() || rule.tags.iter().any(|tag| tag == "casing") {
        return false;
    }
    match (&rule.domain, &rule.detector) {
        // Bounded controller/target checks and agreement evidence have their
        // own guards. Selection never upgrades a diagnostic to an automatic fix.
        (Domain::Orthography, Detector::TsyaHeuristic { .. }) => true,
        (
            Domain::Grammar,
            Detector::SubjectPredicateAgreementBasic { .. }
            | Detector::SubjectPredicateAgreementExpanded { .. }
            | Detector::CoordinatedSubjectPredicateAgreementPrecise { .. }
            // In Chat these two runners only offer a checked dative noun
            // for explicit review, never the broad document corrections.
            | Detector::PrepositionGovernmentBasic { .. }
            | Detector::PrepositionNominalGroupGovernmentBasic { .. },
        ) => true,
        // Only the closed contrast list, not the document valency detectors.
        (Domain::Grammar, Detector::VerbGovernmentBasic { .. }) =>
            rule.id == "ru.grammar.verb_government_basic",
        (Domain::Grammar, Detector::NounGovernmentExpanded { .. }) =>
            rule.id == "ru.grammar.noun_government_expanded",
        (
            Domain::Orthography | Domain::Grammar,
            Detector::ConfusableTokens { .. }
            | Detector::PhraseMap { .. }
            | Detector::CaseSensitivePhraseMap { .. },
        )
        | (
            Domain::Orthography,
            Detector::NegatedVerbSpacingBasic { .. }
            | Detector::NegatedShortParticipleBasic { .. }
            | Detector::ShortParticipleSingleNBasic { .. }
            | Detector::CyrillicLexiconTypoBasic { .. }
            | Detector::ZhiShiChaShcha { .. },
        ) => rule.is_trusted_auto_fix_policy(),
        _ => false,
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct RuleFilter {
    pub profile: Profile,
    pub domains: BTreeSet<Domain>,
    pub severities: BTreeSet<Severity>,
    pub include_rule_ids: BTreeSet<crate::corpus::RuleId>,
    pub exclude_rule_ids: BTreeSet<crate::corpus::RuleId>,
    pub statuses: BTreeSet<StatusFilter>,
}

impl RuleFilter {
    pub fn matches(&self, rule: &Rule) -> bool {
        if self.exclude_rule_ids.contains(&rule.id) {
            return false;
        }

        let selected_by_id = !self.include_rule_ids.is_empty();
        if selected_by_id && !self.include_rule_ids.contains(&rule.id) {
            return false;
        }

        if !self.domains.is_empty() && !self.domains.contains(&rule.domain) {
            return false;
        }
        if !self.severities.is_empty() && !self.severities.contains(&rule.severity) {
            return false;
        }

        if !self.statuses.is_empty() {
            return self.statuses.iter().any(|status| status.matches(rule));
        }

        selected_by_id || self.profile.matches(rule)
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub enum StatusFilter {
    DefaultSafe,
    Implemented,
    Planned,
    Research,
}

impl StatusFilter {
    pub fn matches(self, rule: &Rule) -> bool {
        match self {
            Self::DefaultSafe => rule.is_default_safe(),
            Self::Implemented => rule.status == RuleStatus::Implemented,
            Self::Planned => rule.status == RuleStatus::Planned,
            Self::Research => rule.status == RuleStatus::Research,
        }
    }
}
