fn debug_cmd(
    input: Option<PathBuf>,
    rules: RuleCorpusSource,
    morph_lexicon: Option<PathBuf>,
    no_curated_morph_supplement: bool,
    selection: RuleSelectionArgs,
    suppressions: SuppressionArgs,
    execution_strategy: ExecutionStrategy,
) -> Result<()> {
    let text = read_input(input)?;
    let mut options = check_options(selection, suppressions)?;
    options.collect_timings = true;
    options.execution_strategy = execution_strategy;
    let corpus = load_rules_corpus(&rules)?;
    validate_check_options(&corpus, &options)?;
    let forms = morph_forms_for_text(&text);
    let checker = checker_from_corpus_and_morph(
        corpus,
        morph_lexicon,
        !no_curated_morph_supplement,
        Some(&forms),
    )?;
    options.debug = DebugOptions::enabled();
    let result = checker.check_with_options(&text, &options)?;

    outln!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
