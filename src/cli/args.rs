#[derive(Debug, Parser)]
#[command(
    author,
    version,
    about,
    after_help = "Examples:
  orthos check report.txt
  orthos check-tree --tracked --fail-on warning
  orthos check-jsonl --require-production --require-indexes
  orthos machine-info
  orthos doctor --require-production --require-indexes
Resources:
  standard rules are embedded; checkout builds prefer editable ./rules
  ORTHOS_MORPH_CACHE=/path/cache.bincache overrides morphology discovery
  orthos morph-install installs the verified per-user production cache"
)]
struct Cli {
    /// Project policy config path for check/fix/planning commands; otherwise search ancestors for .orthos.yaml.
    #[arg(long, global = true, value_name = "PATH", conflicts_with = "no_config")]
    config: Option<PathBuf>,
    /// Disable automatic .orthos.yaml discovery for project-policy commands.
    #[arg(long, global = true, conflicts_with = "config")]
    no_config: bool,
    #[command(subcommand)]
    command: Command,
}
#[derive(Debug, Subcommand)]
enum Command {
    /// Check a file or STDIN.
    Check {
        /// Input text file. If omitted, reads STDIN.
        input: Option<PathBuf>,
        #[arg(short, long, help = "Explicit YAML rule directory; otherwise checkout then embedded rules")]
        rules: Option<PathBuf>,
        #[arg(long, help = "Explicit morphology source; otherwise normal production/demo discovery")]
        morph_lexicon: Option<PathBuf>,
        /// Load only the explicitly supplied morphology source, without the built-in project supplement.
        #[arg(long, requires = "morph_lexicon")]
        no_curated_morph_supplement: bool,
        #[command(flatten)]
        morph_requirements: MorphRequirementArgs,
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
        /// Exit with status 2 when at least one diagnostic has this severity or higher.
        #[arg(long, value_enum, value_name = "SEVERITY")]
        fail_on: Option<SeverityArg>,
        /// Execution strategy. Parallel mode is opt-in and final output remains sorted.
        #[arg(long, value_enum, default_value = "serial")]
        execution_strategy: ExecutionStrategyArg,
    },
    /// Recursively check multiple text files with path-aware output.
    CheckTree {
        #[command(flatten)]
        tree: TreeInputArgs,
        #[arg(short, long, help = "Explicit YAML rule directory; otherwise checkout then embedded rules")]
        rules: Option<PathBuf>,
        #[arg(long, help = "Explicit morphology source; otherwise normal production/demo discovery")]
        morph_lexicon: Option<PathBuf>,
        /// Load only the explicitly supplied morphology source, without the built-in project supplement.
        #[arg(long, requires = "morph_lexicon")]
        no_curated_morph_supplement: bool,
        #[command(flatten)]
        morph_requirements: MorphRequirementArgs,
        /// Output format: human, JSONL, or SARIF 2.1.0.
        #[arg(short, long, value_enum, default_value = "human")]
        format: CheckTreeFormat,
        #[command(flatten)]
        selection: RuleSelectionArgs,
        #[command(flatten)]
        suppressions: SuppressionArgs,
        /// Exit with status 2 when any file has this severity or higher.
        #[arg(long, value_enum, value_name = "SEVERITY")]
        fail_on: Option<SeverityArg>,
        /// Number of documents checked concurrently. Defaults to available CPUs capped at 8; output order remains deterministic.
        #[arg(long, value_parser = parse_positive_usize)]
        jobs: Option<usize>,
        /// Execution strategy used inside each file.
        #[arg(long, value_enum, default_value = "serial")]
        execution_strategy: ExecutionStrategyArg,
    },
    /// Check newline-delimited independent documents and emit one JSON issue array per line.
    CheckLines {
        /// Input text file. If omitted, reads STDIN.
        input: Option<PathBuf>,
        #[arg(short, long, help = "Explicit YAML rule directory; otherwise checkout then embedded rules")]
        rules: Option<PathBuf>,
        #[arg(long, help = "Explicit morphology source; otherwise normal production/demo discovery")]
        morph_lexicon: Option<PathBuf>,
        /// Load only the explicitly supplied morphology source, without the built-in project supplement.
        #[arg(long, requires = "morph_lexicon")]
        no_curated_morph_supplement: bool,
        #[command(flatten)]
        selection: RuleSelectionArgs,
        #[command(flatten)]
        suppressions: SuppressionArgs,
        /// At EOF, exit 2 if any line contained this severity or higher.
        #[arg(long, value_enum, value_name = "SEVERITY")]
        fail_on: Option<SeverityArg>,
        /// Reject a line payload larger than this many UTF-8 bytes; LF/CRLF delimiter bytes are excluded.
        #[arg(long, default_value_t = DEFAULT_CHECK_JSONL_MAX_REQUEST_BYTES, value_parser = parse_positive_usize)]
        max_line_bytes: usize,
        /// Bound cumulative production morphology forms retained while streaming lines.
        #[arg(long, default_value_t = DEFAULT_CHECK_JSONL_MAX_CACHED_MORPH_FORMS, value_parser = parse_positive_usize)]
        max_cached_morph_forms: usize,
        #[command(flatten)]
        morph_requirements: MorphRequirementArgs,
        /// Execution strategy used inside each independent document.
        #[arg(long, value_enum, default_value = "serial")]
        execution_strategy: ExecutionStrategyArg,
    },
    /// Check JSONL requests in one long-lived process; request text may contain newlines.
    CheckJsonl(CheckJsonlArgs),
    /// Preview verified fixes, or atomically replace each changed file after a complete tree plan.
    FixTree {
        #[command(flatten)]
        tree: TreeInputArgs,
        #[arg(short, long, help = "Explicit YAML rule directory; otherwise checkout then embedded rules")]
        rules: Option<PathBuf>,
        #[arg(long, help = "Explicit morphology source; otherwise normal production/demo discovery")]
        morph_lexicon: Option<PathBuf>,
        /// Load only the explicitly supplied morphology source, without the built-in project supplement.
        #[arg(long, requires = "morph_lexicon")]
        no_curated_morph_supplement: bool,
        #[command(flatten)]
        morph_requirements: MorphRequirementArgs,
        /// Atomically replace every file whose verified fix closure changes its text.
        #[arg(long, conflicts_with = "fail_on_changes")]
        in_place: bool,
        /// In preview mode, return status 2 if at least one file would change.
        #[arg(long, conflicts_with = "in_place")]
        fail_on_changes: bool,
        /// Output format: human summary or one JSON object per file.
        #[arg(short, long, value_enum, default_value = "human")]
        format: TreeFormat,
        /// Number of documents planned concurrently. Defaults to available CPUs capped at 8; writes remain sequential.
        #[arg(long, value_parser = parse_positive_usize)]
        jobs: Option<usize>,
        #[command(flatten)]
        selection: RuleSelectionArgs,
        #[command(flatten)]
        suppressions: SuppressionArgs,
        /// Execution strategy used inside each file and fix re-check.
        #[arg(long, value_enum, default_value = "serial")]
        execution_strategy: ExecutionStrategyArg,
    },
    /// Apply only exact, non-overlapping replacements proven by the checker.
    Fix(FixArgs),
    /// Run checks and emit a structured analysis/debug snapshot as JSON.
    Debug {
        /// Input text file. If omitted, reads STDIN.
        input: Option<PathBuf>,
        #[arg(short, long, help = "Explicit YAML rule directory; otherwise checkout then embedded rules")]
        rules: Option<PathBuf>,
        #[arg(long, help = "Explicit morphology source; otherwise normal production/demo discovery")]
        morph_lexicon: Option<PathBuf>,
        /// Load only the explicitly supplied morphology source, without the built-in project supplement.
        #[arg(long, requires = "morph_lexicon")]
        no_curated_morph_supplement: bool,
        #[command(flatten)]
        morph_requirements: MorphRequirementArgs,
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
        #[arg(short, long, help = "Explicit YAML rule directory; otherwise checkout then embedded rules")]
        rules: Option<PathBuf>,
        /// Output format.
        #[arg(short, long, default_value = "human")]
        format: Format,
        #[command(flatten)]
        selection: RuleSelectionArgs,
    },
    /// List rules from corpus.
    ListRules {
        #[arg(short, long, help = "Explicit YAML rule directory; otherwise checkout then embedded rules")]
        rules: Option<PathBuf>,
        /// Include planned and research rules. Kept for backward compatibility.
        #[arg(long)]
        all: bool,
        /// Output format. Human mode preserves the historical TSV rows.
        #[arg(short, long, value_enum, default_value = "human")]
        format: Format,
        #[command(flatten)]
        selection: RuleSelectionArgs,
    },
    /// Validate rule corpus only.
    Validate {
        #[arg(short, long, help = "Explicit YAML rule directory; otherwise checkout then embedded rules")]
        rules: Option<PathBuf>,
    },
    /// Run executable examples embedded in selected rules.
    TestExamples {
        #[arg(short, long, help = "Explicit YAML rule directory; otherwise checkout then embedded rules")]
        rules: Option<PathBuf>,
        #[arg(long, help = "Explicit morphology source; otherwise normal production/demo discovery")]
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
    /// Explain one rule, its metadata, and executable examples.
    Explain(ExplainArgs),
    /// Generate shell completion definitions.
    Completions(CompletionArgs),
    /// Inspect project config, rule corpus, and morphology in one command.
    Doctor {
        #[arg(short, long, help = "Explicit YAML rule directory; otherwise checkout then embedded rules")]
        rules: Option<PathBuf>,
        /// Explicit morphology source. Otherwise use normal discovery.
        #[arg(long)]
        morph_lexicon: Option<PathBuf>,
        /// Output format.
        #[arg(short, long, value_enum, default_value = "human")]
        format: Format,
        /// Fail unless production morphology is ready.
        #[arg(long)]
        require_production: bool,
        /// Fail unless current native indexes are ready.
        #[arg(long)]
        require_indexes: bool,
        /// Fail unless the active morphology marker matches TAG.
        #[arg(long, value_name = "TAG")]
        require_release: Option<String>,
    },
    /// Create a starter .orthos.yaml for this project without overwriting existing files.
    Init {
        /// Config path to create. By default use the enclosing Git root, or the current directory outside Git.
        #[arg(long)]
        path: Option<PathBuf>,
    },
    /// Print the JSON Schema for .orthos.yaml and exit.
    ConfigSchema,
    /// Print the JSON Schema bundle for machine JSON/JSONL contracts and check-jsonl protocol v1.
    ProtocolSchema,
    /// Print versioned JSON describing machine-oriented interfaces and exit codes.
    MachineInfo,
    /// Show the discovered/effective project configuration source.
    ConfigStatus {
        /// Output format.
        #[arg(short, long, value_enum, default_value = "human")]
        format: Format,
    },
    /// Download, verify, and install production OpenCorpora morphology natively.
    MorphInstall(MorphInstallArgs),
    /// Show whether Orthos is using production morphology or the bundled demo fallback.
    #[command(after_help = "Install production morphology:
  orthos morph-install
Install into a checkout/custom directory:
  orthos morph-install --dest data/lexicon")]
    MorphStatus {
        #[command(flatten)]
        args: MorphStatusArgs,
    },
    #[command(name = "__set-mtime", hide = true)]
    InternalSetMtime { path: PathBuf, secs: u64, nanos: u32 },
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
        /// Build/refresh matching RLI3 and RLL1 sidecar indexes after compilation.
        #[arg(long)]
        with_indexes: bool,
    },
}
