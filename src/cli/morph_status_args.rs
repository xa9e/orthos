#[derive(Debug, clap::Args)]
struct MorphStatusArgs {
    /// Explicit morphology source. Otherwise discover the production cache via environment, checkout, or per-user data.
    #[arg(long)]
    morph_lexicon: Option<PathBuf>,
    /// Report operation without the built-in project morphology supplement.
    #[arg(long, requires = "morph_lexicon")]
    no_curated_morph_supplement: bool,
    /// Output format.
    #[arg(short, long, value_enum, default_value = "human")]
    format: Format,
    /// Fail when production morphology is unavailable or the binary cache is invalid.
    #[arg(long)]
    require_production: bool,
    /// Also require current native form and lemma indexes (fast selective loading).
    #[arg(long)]
    require_indexes: bool,
    /// Also require the installed morphology release marker to match TAG.
    #[arg(long, value_name = "TAG")]
    require_release: Option<String>,
}
