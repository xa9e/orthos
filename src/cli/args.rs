#[derive(Debug, Parser)]
#[command(author, version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Check a file or STDIN.
    Check {
        /// Input text file. If omitted, reads STDIN.
        input: Option<PathBuf>,
        /// Directory with YAML rule corpus.
        #[arg(short, long, default_value = "rules")]
        rules: PathBuf,
        /// Optional TSV lexicon for morphology-backed rules.
        #[arg(long)]
        morph_lexicon: Option<PathBuf>,
        /// Load only the explicitly supplied morphology source, without the built-in project supplement.
        #[arg(long, requires = "morph_lexicon")]
        no_curated_morph_supplement: bool,
        /// Output format.
        #[arg(short, long, default_value = "human")]
        format: Format,
        #[command(flatten)]
        selection: RuleSelectionArgs,
        #[command(flatten)]
        suppressions: SuppressionArgs,
        /// Print deterministic per-rule timings to stderr.
        #[arg(long)]
        timings: bool,
        /// Execution strategy. Parallel mode is opt-in and final output remains sorted.
        #[arg(long, value_enum, default_value = "serial")]
        execution_strategy: ExecutionStrategyArg,
    },

    /// Check newline-delimited independent documents and emit one JSON issue array per line.
    CheckLines {
        /// Input text file. If omitted, reads STDIN.
        input: Option<PathBuf>,
        /// Directory with YAML rule corpus.
        #[arg(short, long, default_value = "rules")]
        rules: PathBuf,
        /// Optional TSV or binary base lexicon for morphology-backed rules.
        #[arg(long)]
        morph_lexicon: Option<PathBuf>,
        /// Load only the explicitly supplied morphology source, without the built-in project supplement.
        #[arg(long, requires = "morph_lexicon")]
        no_curated_morph_supplement: bool,
        #[command(flatten)]
        selection: RuleSelectionArgs,
        #[command(flatten)]
        suppressions: SuppressionArgs,
        /// Execution strategy used inside each independent document.
        #[arg(long, value_enum, default_value = "serial")]
        execution_strategy: ExecutionStrategyArg,
    },

    /// Apply only exact, non-overlapping replacements proven by the checker.
    Fix {
        /// Input text file. If omitted, reads STDIN.
        input: Option<PathBuf>,
        /// Directory with YAML rule corpus.
        #[arg(short, long, default_value = "rules")]
        rules: PathBuf,
        /// Optional TSV or binary morphology lexicon.
        #[arg(long)]
        morph_lexicon: Option<PathBuf>,
        /// Load only the explicitly supplied morphology source, without the built-in project supplement.
        #[arg(long, requires = "morph_lexicon")]
        no_curated_morph_supplement: bool,
        /// Write corrected text to this path instead of STDOUT.
        #[arg(short, long, conflicts_with = "in_place")]
        output: Option<PathBuf>,
        /// Atomically replace the input file. Requires an input path.
        #[arg(long, conflicts_with = "output")]
        in_place: bool,
        #[command(flatten)]
        selection: RuleSelectionArgs,
        #[command(flatten)]
        suppressions: SuppressionArgs,
        /// Execution strategy. Parallel mode is opt-in and final output remains deterministic.
        #[arg(long, value_enum, default_value = "serial")]
        execution_strategy: ExecutionStrategyArg,
    },

    /// Run checks and emit a structured analysis/debug snapshot as JSON.
    Debug {
        /// Input text file. If omitted, reads STDIN.
        input: Option<PathBuf>,
        /// Directory with YAML rule corpus.
        #[arg(short, long, default_value = "rules")]
        rules: PathBuf,
        /// Optional TSV lexicon for morphology-backed rules.
        #[arg(long)]
        morph_lexicon: Option<PathBuf>,
        /// Load only the explicitly supplied morphology source, without the built-in project supplement.
        #[arg(long, requires = "morph_lexicon")]
        no_curated_morph_supplement: bool,
        #[command(flatten)]
        selection: RuleSelectionArgs,
        #[command(flatten)]
        suppressions: SuppressionArgs,
        /// Execution strategy. Parallel mode is opt-in and final output remains sorted.
        #[arg(long, value_enum, default_value = "serial")]
        execution_strategy: ExecutionStrategyArg,
    },
    /// Show the deterministic execution plan without running detectors.
    Plan {
        /// Directory with YAML rule corpus.
        #[arg(short, long, default_value = "rules")]
        rules: PathBuf,
        /// Output format.
        #[arg(short, long, default_value = "human")]
        format: Format,
        #[command(flatten)]
        selection: RuleSelectionArgs,
    },
    /// List rules from corpus.
    ListRules {
        /// Directory with YAML rule corpus.
        #[arg(short, long, default_value = "rules")]
        rules: PathBuf,
        /// Include planned and research rules. Kept for backward compatibility.
        #[arg(long)]
        all: bool,
        #[command(flatten)]
        selection: RuleSelectionArgs,
    },
    /// Validate rule corpus only.
    Validate {
        /// Directory with YAML rule corpus.
        #[arg(short, long, default_value = "rules")]
        rules: PathBuf,
    },
    /// Run executable examples embedded in selected rules.
    TestExamples {
        /// Directory with YAML rule corpus.
        #[arg(short, long, default_value = "rules")]
        rules: PathBuf,
        /// Optional TSV or binary lexicon for morphology-backed rules.
        #[arg(long)]
        morph_lexicon: Option<PathBuf>,
        /// Load only the explicitly supplied morphology source, without the built-in project supplement.
        #[arg(long, requires = "morph_lexicon")]
        no_curated_morph_supplement: bool,
        /// Run every selected rule on each valid example and fail on any diagnostic.
        #[arg(long)]
        cross_rule_valid: bool,
        #[command(flatten)]
        selection: RuleSelectionArgs,
    },
    /// Compile a TSV lexicon or upgrade an existing binary cache.
    CompileLexicon {
        /// Input TSV lexicon or .bincache path.
        #[arg(long)]
        input: PathBuf,
        /// Output binary cache path.
        #[arg(long)]
        output: PathBuf,
        /// Stream a TSV sorted by its raw form column instead of loading it fully.
        #[arg(long)]
        sorted_tsv: bool,
    },
}

#[derive(Debug, Clone, clap::Args)]
struct RuleSelectionArgs {
    /// Rule profile: default, strict, typography-only, grammar-research.
    #[arg(long, value_enum, default_value = "default")]
    profile: ProfileArg,
    /// Restrict to domains. Repeat or comma-separate: grammar,punctuation.
    #[arg(long = "domain", value_delimiter = ',', value_parser = parse_domain)]
    domains: Vec<Domain>,
    /// Restrict to severities. Repeat or comma-separate: error,warning,info.
    #[arg(long = "severity", value_delimiter = ',', value_parser = parse_severity)]
    severities: Vec<Severity>,
    /// Restrict to rule ids. Repeat or comma-separate exact ids.
    #[arg(long = "rule-id", value_delimiter = ',')]
    include_rule_ids: Vec<String>,
    /// Exclude rule ids. Repeat or comma-separate exact ids.
    #[arg(long = "exclude-rule", value_delimiter = ',')]
    exclude_rule_ids: Vec<String>,
    /// Override profile by status/default-safety. Values: default-safe, implemented, planned, research.
    #[arg(long = "status", value_delimiter = ',', value_parser = parse_status_filter)]
    statuses: Vec<StatusFilter>,
}

#[derive(Debug, Clone, Default, clap::Args)]
struct SuppressionArgs {
    /// Enable orthos-disable-* directives embedded in text.
    #[arg(long)]
    allow_inline_suppressions: bool,
    /// Suppress a rule for the whole input file. Use exact ids or `all`; repeat or comma-separate.
    #[arg(long = "suppress-rule", value_delimiter = ',')]
    file_rule_ids: Vec<String>,
}

#[derive(Debug, Copy, Clone, ValueEnum)]
#[value(rename_all = "kebab-case")]
enum ProfileArg {
    Default,
    Strict,
    TypographyOnly,
    GrammarResearch,
}

impl From<ProfileArg> for Profile {
    fn from(value: ProfileArg) -> Self {
        match value {
            ProfileArg::Default => Self::Default,
            ProfileArg::Strict => Self::Strict,
            ProfileArg::TypographyOnly => Self::TypographyOnly,
            ProfileArg::GrammarResearch => Self::GrammarResearch,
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

#[cfg(test)]
mod cli_args_tests {
    use super::*;

    #[test]
    fn pure_morphology_flag_requires_explicit_lexicon() {
        assert!(Cli::try_parse_from(["orthos", "check", "--no-curated-morph-supplement"]).is_err());

        let cli = Cli::try_parse_from([
            "orthos",
            "check",
            "--morph-lexicon",
            "fixture.tsv",
            "--no-curated-morph-supplement",
        ])
        .expect("pure morphology mode parses with an explicit lexicon");
        let Command::Check {
            morph_lexicon,
            no_curated_morph_supplement,
            ..
        } = cli.command
        else {
            panic!("check command expected");
        };
        assert_eq!(morph_lexicon, Some(PathBuf::from("fixture.tsv")));
        assert!(no_curated_morph_supplement);
    }
}
