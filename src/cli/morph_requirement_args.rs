#[derive(Debug, Clone, Default, clap::Args)]
struct MorphRequirementArgs {
    /// Fail startup unless production morphology is ready.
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
        enforce_cli_morph_requirements(
            morph_lexicon,
            include_curated_supplement,
            self.require_production,
            self.require_indexes,
            self.require_release.as_deref(),
        )
    }
}
