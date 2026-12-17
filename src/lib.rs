#![forbid(unsafe_code)]

//! Rule-based Russian proofreading core.
//!
//! The library deliberately separates the rule corpus from the engine. Rules are
//! loaded from YAML, validated, then executed by detector implementations.

pub mod analysis;
pub mod corpus;
pub mod debug;
pub mod detector;
pub mod engine;
pub mod fix;
pub mod issue;
pub(crate) mod keyboard;
pub(crate) mod lexical_lattice;
pub mod morph;
pub mod syntax;
pub mod technical;
pub mod text;

pub use analysis::{
    AnalysisContext, AnalysisContextSummary, TokenIndex, TokenMorphAnalysisCache, TokenRange,
};
pub use corpus::{
    Capability, Confidence, Corpus, Detector, Domain, EvidenceKind, FalsePositiveRisk, Level,
    LinguisticConcept, PatternKind, Rule, RuleCondition, RuleEvidence, RuleFamily, RuleId,
    RuleIdError, RulePattern, RuleStatus, Severity, SourceAuthority, SourceRef, SourceRefId,
    SourceRefIdError, SourceType,
};
pub use debug::{
    AdjectiveGovernmentDebugEntry, AdjectiveGovernmentInventoryDebug, AnalysisDebugSnapshot,
    DebugLimits, DebugOptions, DebugReport, DistributivePeriodInventoryDebug, EngineDebugSnapshot,
    FactStoreDebugSnapshot, GovernmentFrameDebugEntry, GovernmentFrameModelRefDebug,
    LanguageModelDebugSnapshot, PartitiveQuantifierInventoryDebug, RuleExecutionDebug,
    TokenDebugEntry, TokenMorphDebugEntry, VerbGovernmentInventoryDebug,
};
pub use detector::{DetectorMetadata, DetectorRegistry, DetectorRunner, default_detector_registry};
pub use engine::{
    CapabilityRegistry, CheckOptions, CheckResult, CheckedIssues, Checker, CheckerBuilder,
    EngineTimings, ExecutionPlan, ExecutionPlanSummary, ExecutionStrategy, PlannedRuleSummary,
    Profile, RuleFilter, RuleTiming, SkippedRule, SkippedRuleReason, StatusFilter,
    SuppressionOptions, check_text,
};
pub use fix::{
    AppliedFix, FixClosureStage, FixSkipReason, PlannedFixes, PostconditionSafeFixClosure,
    PostconditionSafeFixes, SkippedFix, apply_editor_issue_replacements, apply_issue_replacements,
    apply_verified_issue_replacements, retain_postcondition_safe_fix_closure,
    retain_postcondition_safe_fixes,
};
pub use issue::{Issue, Position, Span};
pub use morph::{
    AdjectiveForm, AdjectiveGovernment, AdjectiveGovernmentComplementKind,
    AdjectiveGovernmentFixture, AdjectiveGovernmentFixtureSet, AdjectiveGovernmentRegistry,
    AdjectiveGovernmentSeedError, AgreementCheck, AgreementConflict, AgreementFeatureKind,
    AgreementRelationKind, AgreementSignature, AmbiguityPolicy, Analysis, AnalyzerCapabilities,
    Animacy, Aspect, Case, CliticHyphenGroup, CliticHyphenSuggestion, CliticPosition, Degree,
    DerivationConfidence, DictionaryFormat, DictionaryImportError, DictionaryImporter,
    DictionaryMetadata, DistributivePeriod, DistributivePeriodRegistry,
    DistributivePeriodSeedError, FeatureConstraintSet, Gender, GovernmentCheck, GovernmentConflict,
    GovernmentRelationKind, Grammeme, LemmaId, LicenseStatus, Mood, MorphAnalysis, MorphAnalyzer,
    MorphCompatibility, MorphFeatures, MorphLexicon, MorphemeEntry, MorphemeInventory,
    MorphemeKind, MorphemeProductivity, MorphemeSegment, NegationSpacingSuggestion, Number,
    NumeralGovernmentClass, NumeralGovernmentExpectation, NumeralNounCompatibility,
    OpenCorporaCsvDictionaryImporter, OpenCorporaXmlDictionaryImporter, ParadigmId, PartOfSpeech,
    PartitiveQuantifier, PartitiveQuantifierRegistry, PartitiveQuantifierSeedError, Person,
    PredicateAgreementSignature, PrefixAssimilationSuggestion, PrefixInitialIYShiftSuggestion,
    PrepositionGovernment, PrepositionGovernmentRegistry, ProjectTsvDictionaryImporter,
    PymorphyExportDictionaryImporter, RussianCliticModel, RussianDerivationModel, SourceId,
    StressAvailability, StressInfo, StressRecord, StressTsvImporter, SubjectAgreementSignature,
    SubjectPredicateRole, Tense, UnknownTokenBehavior, VerbForm, VerbGovernment,
    VerbGovernmentComplementKind, VerbGovernmentFalsePositiveFixture,
    VerbGovernmentFalsePositiveFixtureSet, VerbGovernmentFixture, VerbGovernmentFixtureSet,
    VerbGovernmentKey, VerbGovernmentRegistry, VerbGovernmentSeedError, Voice, WordFormationParse,
    adj_noun_agreement_check, adjective_government_allows_nominal_complement,
    animacy_aware_accusative_compatibility, can_agree_as_adj_noun, case_compatibility,
    confidently_reject_adj_noun_agreement, confidently_reject_subject_predicate_agreement,
    distributive_period_allows_number_mismatch, gender_compatibility,
    has_compatible_case_number_gender, number_compatibility, numeral_government_class,
    numeral_government_compatibility, numeral_government_expectation, numeral_noun_agreement_check,
    numeral_noun_compatibility, partitive_quantifier_allows_preposed_dependent,
    predicate_agreement_signature, prefix_final_z_s_suggestion, prefix_initial_i_y_suggestion,
    preposition_government_check, split_negated_verb_candidate, subject_agreement_signature,
    subject_allows_feminine_semantic_agreement, subject_predicate_agreement_check,
    subject_predicate_compatibility,
};
pub use syntax::{
    AgreementGraph, AgreementGraphEdge, AgreementGraphEdgeKind, AmbiguityClass, AmbiguityModel,
    ClauseBoundary, ClauseBoundaryKind, ClauseBoundaryMap, ClauseCandidate, ClauseTerm,
    ClauseTermRole, ConfidencePolicy, ConstructionPattern, ConstructionPatternKind,
    ConstructionPatternMatch, DiagnosticAssumption, DiagnosticConflict, DiagnosticFact,
    DiagnosticProof, DiagnosticProofKind, GovernmentFrame, GovernmentFrameKind,
    GovernmentFrameModelRef, GovernmentFrameSource, LinguisticFactStore, MorphosyntacticConstraint,
    MorphosyntacticRelation, MorphosyntacticRelationKind, MorphosyntacticRole, MorphosyntacticTerm,
    MorphosyntaxDocument, ProofConfidence, ProofSignalKind, RuleCapabilityContract,
    SuppressedAlternative, SuppressionReason, SyntacticIsland, SyntacticIslandKind,
    SyntacticIslandMap, SyntaxConfidence, TokenAmbiguity,
};
