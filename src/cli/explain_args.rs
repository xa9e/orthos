#[derive(Debug, Clone, clap::Args)]
struct ExplainArgs {
    /// Stable Orthos rule id to inspect.
    rule_id: String,
    #[arg(short, long, help = "Explicit YAML rule directory; otherwise checkout then embedded rules")]
    rules: Option<PathBuf>,
    /// Output format.
    #[arg(short, long, value_enum, default_value = "human")]
    format: Format,
}
