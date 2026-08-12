#[derive(Debug, Clone, Eq, PartialEq, Serialize)]
struct FixBatch {
    text: String,
    applied: Vec<AppliedFix>,
    skipped: Vec<SkippedFix>,
}

/// Exact non-overlapping replacements selected for application, before
/// document-level postconditions have been re-checked.
///
/// The payload is private and this type is not deserializable, so callers
/// cannot fabricate a plan that bypasses span/overlap/authority checks.
/// The postcondition transition consumes the plan:
///
/// ```compile_fail
/// use orthos::{apply_issue_replacements, retain_postcondition_safe_fixes};
///
/// let planned = apply_issue_replacements("", &[]);
/// let _safe = retain_postcondition_safe_fixes("", &[], planned, |_| Ok(Vec::new())).unwrap();
/// let _use_after_transition = planned.text();
/// ```
#[derive(Debug, Clone, Eq, PartialEq, Serialize)]
#[serde(transparent)]
#[must_use = "a fix plan must be inspected or postcondition-validated explicitly"]
pub struct PlannedFixes(FixBatch);

/// Fixes whose cumulative document-level postconditions were re-checked.
///
/// This type can only be produced inside the fix module by consuming a
/// [`PlannedFixes`] value; it has no public constructor and no `Deserialize`
/// implementation that could bypass the transition.
///
/// ```compile_fail
/// use orthos::PostconditionSafeFixes;
///
/// let _forged = PostconditionSafeFixes(Default::default());
/// ```
#[derive(Debug, Clone, Eq, PartialEq, Serialize)]
#[serde(transparent)]
#[must_use = "postcondition-safe fixes should be inspected or written explicitly"]
pub struct PostconditionSafeFixes(FixBatch);

/// One transition inside a bounded fix closure.
///
/// Applied spans are interpreted only against [`Self::source_text`]. Keeping
/// the source text with the stage prevents callers from accidentally treating
/// edits from later checker runs as coordinates in the original document.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FixClosureStage {
    source_text: String,
    result_text: String,
    applied: Vec<AppliedFix>,
}

impl FixClosureStage {
    pub fn source_text(&self) -> &str {
        &self.source_text
    }

    pub fn result_text(&self) -> &str {
        &self.result_text
    }

    pub fn applied(&self) -> &[AppliedFix] {
        &self.applied
    }
}

/// Final document state produced by a bounded sequence of freshly re-checked
/// verified fix plans.
///
/// Intermediate stage texts are not claimed to satisfy document-level
/// postconditions. This capability exists only when the final text satisfies
/// the original strict postconditions and every transition decreases the rules
/// that licensed its own edits.
///
/// Stages deliberately remain separate because their spans belong to different
/// source texts and cannot be soundly flattened without rebasing.
///
/// ```compile_fail
/// use orthos::PostconditionSafeFixClosure;
///
/// let _forged = PostconditionSafeFixClosure {
///     text: String::new(),
///     stages: Vec::new(),
///     skipped: Vec::new(),
/// };
/// ```
#[derive(Debug, Clone, Eq, PartialEq)]
#[must_use = "postcondition-safe fix closures should be inspected or written explicitly"]
pub struct PostconditionSafeFixClosure {
    text: String,
    stages: Vec<FixClosureStage>,
    skipped: Vec<SkippedFix>,
}

impl PostconditionSafeFixClosure {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn stages(&self) -> &[FixClosureStage] {
        &self.stages
    }

    pub fn stage_count(&self) -> usize {
        self.stages.len()
    }

    pub fn applied_count(&self) -> usize {
        self.stages.iter().map(|stage| stage.applied.len()).sum()
    }

    /// Skips from the original-source plan. Later-stage diagnostics live in a
    /// different coordinate space and are intentionally not flattened here.
    pub fn skipped(&self) -> &[SkippedFix] {
        &self.skipped
    }
}

macro_rules! fix_batch_accessors {
    ($type:ty) => {
        impl $type {
            pub fn text(&self) -> &str {
                &self.0.text
            }

            pub fn applied(&self) -> &[AppliedFix] {
                &self.0.applied
            }

            pub fn skipped(&self) -> &[SkippedFix] {
                &self.0.skipped
            }
        }
    };
}

fix_batch_accessors!(PlannedFixes);
fix_batch_accessors!(PostconditionSafeFixes);

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct AppliedFix {
    pub rule_id: crate::corpus::RuleId,
    pub span: Span,
    pub replacement: String,
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct SkippedFix {
    pub rule_id: crate::corpus::RuleId,
    pub span: Span,
    pub reason: FixSkipReason,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FixSkipReason {
    MissingReplacement,
    InsufficientConfidence,
    InvalidSpan,
    NoOp,
    Duplicate,
    Overlap,
    PostconditionFailed,
}
