#[derive(Debug, Clone)]
pub struct ExecutionPlan<'a> {
    pub rules: Vec<&'a Rule>,
    pub skipped_rules: Vec<SkippedRule>,
}

impl<'a> ExecutionPlan<'a> {
    pub fn selected_rule_count(&self) -> usize {
        self.rules.len()
    }

    pub fn skipped_rule_count(&self) -> usize {
        self.skipped_rules.len()
    }

    pub fn summary(&self) -> ExecutionPlanSummary {
        ExecutionPlanSummary {
            selected_rule_count: self.selected_rule_count(),
            skipped_rule_count: self.skipped_rule_count(),
            selected_rules: self
                .rules
                .iter()
                .map(|rule| PlannedRuleSummary {
                    rule_id: rule.id.clone(),
                    detector_kind: rule.detector.kind().to_owned(),
                    domain: rule.domain,
                    severity: rule.severity,
                    status: rule.status,
                    required_capabilities: rule.requires.clone(),
                })
                .collect(),
            skipped_rules: self.skipped_rules.clone(),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Deserialize, Serialize)]
pub struct ExecutionPlanSummary {
    pub selected_rule_count: usize,
    pub skipped_rule_count: usize,
    pub selected_rules: Vec<PlannedRuleSummary>,
    pub skipped_rules: Vec<SkippedRule>,
}

#[derive(Debug, Clone, Eq, PartialEq, Deserialize, Serialize)]
pub struct PlannedRuleSummary {
    pub rule_id: crate::corpus::RuleId,
    pub detector_kind: String,
    pub domain: Domain,
    pub severity: Severity,
    pub status: RuleStatus,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_capabilities: Vec<Capability>,
}

#[derive(Debug, Clone, Eq, PartialEq, Deserialize, Serialize)]
pub struct SkippedRule {
    pub rule_id: crate::corpus::RuleId,
    pub reason: SkippedRuleReason,
}

#[derive(Debug, Clone, Eq, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum SkippedRuleReason {
    UnknownDetectorKind(String),
    MissingCapabilities(Vec<Capability>),
}

// A mention cue or code fence can change far from an otherwise identical
// span. Bind once per result with manual suggestions, never in the checker
// or the plan cache. Do not serialize or log the captured document.
#[derive(Clone)]
struct ReviewInput(Arc<str>);

impl std::fmt::Debug for ReviewInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ReviewInput(..)")
    }
}

/// Diagnostics produced by one checker execution.
///
/// `issues` is private so callers cannot mutate arbitrary diagnostics into a
/// checker-issued result and then pass them to the verified auto-fix pipeline.
#[derive(Debug, Clone, Serialize)]
#[must_use = "checker diagnostics should be inspected, serialized, or converted explicitly"]
pub struct CheckResult {
    issues: Vec<Issue>,
    #[serde(skip)]
    trusted_fix_rule_ids: BTreeSet<crate::corpus::RuleId>,
    #[serde(skip)]
    review_input: Option<ReviewInput>,
    pub execution_plan: ExecutionPlanSummary,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timings: Option<EngineTimings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debug: Option<DebugReport>,
}

/// Read-only capability proving that a slice of issues originated from a
/// [`Checker`](crate::Checker) result rather than an arbitrary caller-built
/// `Vec<Issue>`.
///
/// ```compile_fail
/// use orthos::CheckedIssues;
///
/// let _forged = CheckedIssues { issues: &[] };
/// ```
#[derive(Debug, Copy, Clone)]
#[must_use = "checked issue provenance is a capability for verified operations"]
pub struct CheckedIssues<'a> {
    issues: &'a [Issue],
    review_input: Option<&'a ReviewInput>,
    trusted_fix_rule_ids: &'a BTreeSet<crate::corpus::RuleId>,
}

impl<'a> CheckedIssues<'a> {
    pub fn as_slice(self) -> &'a [Issue] {
        self.issues
    }

    /// Read proof-backed, mutually exclusive options for one issue, only on
    /// the exact input from which this result was obtained. Never plans a fix.
    pub fn review_alternatives(self, text: &str, issue_index: usize) -> &'a [String] {
        if !self.matches_review_input(text) {
            return &[];
        }
        self.issues.get(issue_index)
            .filter(|issue| issue.replacement.is_none())
            .and_then(|issue| issue.proof.as_ref().map(|proof| proof.lexical_choices(text, issue.span)))
            .unwrap_or(&[])
    }

    pub(crate) fn trusted_fix_rule_ids(self) -> &'a BTreeSet<crate::corpus::RuleId> {
        self.trusted_fix_rule_ids
    }

    pub(crate) fn matches_review_input(self, text: &str) -> bool {
        self.review_input.is_none_or(|input| input.0.as_ref() == text)
    }

    #[cfg(test)]
    pub(crate) fn from_slice_for_internal_use(
        issues: &'a [Issue],
        trusted_fix_rule_ids: &'a BTreeSet<crate::corpus::RuleId>,
    ) -> Self {
        Self {
            issues,
            review_input: None,
            trusted_fix_rule_ids,
        }
    }
}

impl CheckResult {
    pub fn issues(&self) -> &[Issue] {
        &self.issues
    }

    pub fn checked_issues(&self) -> CheckedIssues<'_> {
        CheckedIssues {
            issues: &self.issues,
            review_input: self.review_input.as_ref(),
            trusted_fix_rule_ids: &self.trusted_fix_rule_ids,
        }
    }

    pub fn into_issues(self) -> Vec<Issue> {
        self.issues
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EngineTimings {
    pub rules: Vec<RuleTiming>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RuleTiming {
    pub rule_id: crate::corpus::RuleId,
    pub elapsed_micros: u64,
    pub issue_count: usize,
}

#[derive(Debug)]
struct RuleExecutionOutput {
    issues: Vec<Issue>,
    timing: Option<RuleTiming>,
    debug: Option<RuleExecutionDebug>,
}

fn flatten_rule_outputs(
    outputs: Vec<RuleExecutionOutput>,
) -> (Vec<Issue>, Vec<RuleTiming>, Vec<RuleExecutionDebug>) {
    let mut issues = Vec::new();
    let mut timings = Vec::new();
    let mut debug = Vec::new();

    for output in outputs {
        issues.extend(output.issues);
        if let Some(timing) = output.timing {
            timings.push(timing);
        }
        if let Some(entry) = output.debug {
            debug.push(entry);
        }
    }

    (issues, timings, debug)
}
