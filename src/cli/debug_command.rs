struct DebugCommandArgs {
    input: Option<PathBuf>,
    rules: RuleCorpusSource,
    morph_lexicon: Option<PathBuf>,
    no_curated_morph_supplement: bool,
    morph_requirements: MorphRequirementArgs,
    selection: RuleSelectionArgs,
    suppressions: SuppressionArgs,
    execution_strategy: ExecutionStrategy,
}

fn debug_cmd(args: DebugCommandArgs) -> Result<()> {
    args.morph_requirements.enforce(
        args.morph_lexicon.clone(),
        !args.no_curated_morph_supplement,
    )?;
    let text = read_input(args.input)?;
    let mut options = check_options(args.selection, args.suppressions)?;
    options.collect_timings = true;
    options.execution_strategy = args.execution_strategy;
    let corpus = load_rules_corpus(&args.rules)?;
    validate_check_options(&corpus, &options)?;
    let forms = morph_forms_for_text(&text);
    let checker = checker_from_corpus_and_morph(
        corpus,
        args.morph_lexicon,
        !args.no_curated_morph_supplement,
        Some(&forms),
    )?;
    options.debug = DebugOptions::enabled();
    let result = checker.check_with_options(&text, &options)?;

    outln!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
