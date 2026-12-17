#[derive(Debug, Copy, Clone, ValueEnum)]
#[value(rename_all = "kebab-case")]
enum ProfileArg {
    Default,
    /// Low-noise proofreading for messages, without editorial punctuation or casing.
    Chat,
    Strict,
    TypographyOnly,
    GrammarResearch,
}

impl From<ProfileArg> for Profile {
    fn from(value: ProfileArg) -> Self {
        match value {
            ProfileArg::Default => Self::Default,
            ProfileArg::Chat => Self::Chat,
            ProfileArg::Strict => Self::Strict,
            ProfileArg::TypographyOnly => Self::TypographyOnly,
            ProfileArg::GrammarResearch => Self::GrammarResearch,
        }
    }
}

#[derive(Debug, Copy, Clone, ValueEnum)]
#[value(rename_all = "kebab-case")]
enum SeverityArg {
    Info,
    Warning,
    Error,
}

impl From<SeverityArg> for Severity {
    fn from(value: SeverityArg) -> Self {
        match value {
            SeverityArg::Info => Self::Info,
            SeverityArg::Warning => Self::Warning,
            SeverityArg::Error => Self::Error,
        }
    }
}

#[derive(Debug, Copy, Clone, ValueEnum)]
enum Format {
    Human,
    Json,
}

#[derive(Debug, Copy, Clone, ValueEnum)]
#[value(rename_all = "kebab-case")]
enum CheckTreeFormat {
    Human,
    Jsonl,
    Sarif,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, ValueEnum)]
#[value(rename_all = "kebab-case")]
enum FixFormat {
    Text,
    Json,
}

#[derive(Debug, Copy, Clone, ValueEnum)]
#[value(rename_all = "kebab-case")]
enum TreeFormat {
    Human,
    Jsonl,
}

#[derive(Debug, Copy, Clone, ValueEnum)]
#[value(rename_all = "kebab-case")]
enum ExecutionStrategyArg {
    Serial,
    DeterministicParallel,
}

impl From<ExecutionStrategyArg> for ExecutionStrategy {
    fn from(value: ExecutionStrategyArg) -> Self {
        match value {
            ExecutionStrategyArg::Serial => Self::Serial,
            ExecutionStrategyArg::DeterministicParallel => Self::DeterministicParallel,
        }
    }
}
