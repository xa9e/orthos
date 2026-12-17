#[derive(Debug, Clone, Default, clap::Args)]
struct MorphRequirementArgs {
    /// Require production morphology even for an explicitly supplied lexicon.
    #[arg(long)]
    require_production: bool,
    /// Fail startup unless current native morphology indexes are ready.
    #[arg(long)]
    require_indexes: bool,
    /// Fail startup unless the active morphology release marker matches TAG.
    #[arg(long, value_name = "TAG")]
    require_release: Option<String>,
}

impl MorphRequirementArgs {
    fn enforce(
        &self,
        morph_lexicon: Option<PathBuf>,
        include_curated_supplement: bool,
    ) -> Result<()> {
        // Real checks use the full indexed cache unless the caller explicitly
        // names a lexicon, as fixture tests do with `--morph-lexicon demo_morph.tsv`.
        let discovered = morph_lexicon.is_none();
        enforce_cli_morph_requirements(
            morph_lexicon,
            include_curated_supplement,
            discovered || self.require_production,
            discovered || self.require_indexes,
            self.require_release.as_deref(),
        )
    }
}
