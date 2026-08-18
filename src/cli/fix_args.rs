#[derive(Debug, clap::Args)]
struct FixArgs {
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
    /// Write corrected text to this path instead of STDOUT.
    #[arg(short, long, conflicts_with = "in_place")]
    output: Option<PathBuf>,
    /// Atomically replace the input file. Requires an input path.
    #[arg(long, conflicts_with = "output")]
    in_place: bool,
    /// STDOUT format. JSON mode is an in-memory machine result and cannot write files.
    #[arg(long, value_enum, default_value = "text")]
    format: FixFormat,
    /// Suppress the normal fix summary on STDERR.
    #[arg(long)]
    quiet: bool,
    /// Return status 2 when at least one verified change is available/applied.
    #[arg(long)]
    fail_on_changes: bool,
    #[command(flatten)]
    selection: RuleSelectionArgs,
    #[command(flatten)]
    suppressions: SuppressionArgs,
    /// Execution strategy. Parallel mode is opt-in and final output remains deterministic.
    #[arg(long, value_enum, default_value = "serial")]
    execution_strategy: ExecutionStrategyArg,
}
